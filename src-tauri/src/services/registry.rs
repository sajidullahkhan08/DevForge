//! Registry service: loads, validates and queries curated package definitions
//! and profiles.

use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, RwLock};

use crate::error::{AppError, Result};
use crate::types::{
    normalize_checksum, InstallationMethod, OsFamily, PackageCategory, PackageDefinition,
    PackageId, ProfileDefinition,
};
use crate::utils::text::score_text_match;
use crate::utils::version::compare_versions;

const ARCHIVE_JSON: &str = include_str!("../../catalogue/archive.json");
const WINGET_JSON: &str = include_str!("../../catalogue/winget.json");
const PROFILES_JSON: &str = include_str!("../../catalogue/profiles.json");

static ENV_NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").expect("valid regex"));
static SHA256_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9a-f]{64}$").expect("valid regex"));

#[derive(Debug, Deserialize)]
struct PackagesFile {
    packages: Vec<PackageDefinition>,
}

#[derive(Debug, Deserialize)]
struct ProfilesFile {
    profiles: Vec<ProfileDefinition>,
}

#[derive(Debug, Default)]
struct RegistryData {
    packages: Vec<PackageDefinition>,
    index: HashMap<PackageId, usize>,
    profiles: Vec<ProfileDefinition>,
}

/// Registry service holding validated catalogue data in memory.
#[derive(Debug, Default)]
pub struct RegistryService {
    data: RwLock<RegistryData>,
}

impl RegistryService {
    /// Load the embedded catalogue (archive + winget packages + profiles).
    pub fn load_embedded() -> Result<Self> {
        let service = Self::default();
        service.reload_embedded()?;
        Ok(service)
    }

    /// Reload the embedded catalogue in place.
    pub fn reload_embedded(&self) -> Result<()> {
        let archive: PackagesFile = serde_json::from_str(ARCHIVE_JSON)?;
        let winget: PackagesFile = serde_json::from_str(WINGET_JSON)?;
        let profiles: ProfilesFile = serde_json::from_str(PROFILES_JSON)?;
        let mut packages = archive.packages;
        packages.extend(winget.packages);
        self.replace_data(packages, profiles.profiles)
    }

    /// Load packages from an external JSON file (e.g. a user catalogue).
    /// Package ids that already exist are rejected to keep the catalogue trusted.
    pub fn load_package_file(&self, path: &Path) -> Result<usize> {
        let content = std::fs::read_to_string(path)?;
        let file: PackagesFile = serde_json::from_str(&content)?;
        let mut data = self
            .data
            .write()
            .map_err(|_| AppError::Other("registry lock poisoned".into()))?;
        let mut added = 0;
        for mut pkg in file.packages {
            Self::validate_package(&pkg)?;
            if data.index.contains_key(&pkg.id) {
                return Err(AppError::Validation(format!(
                    "package '{}' already exists in the catalogue",
                    pkg.id
                )));
            }
            pkg.versions
                .sort_by(|a, b| compare_versions(&a.version, &b.version));
            let idx = data.packages.len();
            data.index.insert(pkg.id.clone(), idx);
            data.packages.push(pkg);
            added += 1;
        }
        Ok(added)
    }

    fn replace_data(
        &self,
        mut packages: Vec<PackageDefinition>,
        profiles: Vec<ProfileDefinition>,
    ) -> Result<()> {
        let mut index = HashMap::new();
        for pkg in &mut packages {
            Self::validate_package(pkg)?;
            if index.insert(pkg.id.clone(), 0usize).is_some() {
                return Err(AppError::Validation(format!(
                    "duplicate package id '{}'",
                    pkg.id
                )));
            }
            pkg.versions
                .sort_by(|a, b| compare_versions(&a.version, &b.version));
        }
        for (i, pkg) in packages.iter().enumerate() {
            // Validate dependency references now that all ids are known.
            for dep in &pkg.dependencies {
                if !index.contains_key(&dep.package_id) {
                    return Err(AppError::Validation(format!(
                        "package '{}' depends on unknown package '{}'",
                        pkg.id, dep.package_id
                    )));
                }
                if dep.package_id == pkg.id {
                    return Err(AppError::Validation(format!(
                        "package '{}' depends on itself",
                        pkg.id
                    )));
                }
            }
            index.insert(pkg.id.clone(), i);
        }
        for profile in &profiles {
            for p in &profile.packages {
                if !index.contains_key(&p.package_id) {
                    return Err(AppError::Validation(format!(
                        "profile '{}' references unknown package '{}'",
                        profile.id, p.package_id
                    )));
                }
            }
        }
        let mut data = self
            .data
            .write()
            .map_err(|_| AppError::Other("registry lock poisoned".into()))?;
        data.packages = packages;
        data.index = index;
        data.profiles = profiles;
        Ok(())
    }

    /// Validate a single package definition.
    pub fn validate_package(pkg: &PackageDefinition) -> Result<()> {
        if pkg.name.trim().is_empty() {
            return Err(AppError::Validation(format!(
                "package '{}' has an empty name",
                pkg.id
            )));
        }
        if pkg.versions.is_empty() {
            return Err(AppError::Validation(format!(
                "package '{}' has no versions",
                pkg.id
            )));
        }
        let defaults = pkg.versions.iter().filter(|v| v.is_default).count();
        if defaults > 1 {
            return Err(AppError::Validation(format!(
                "package '{}' has multiple default versions",
                pkg.id
            )));
        }
        for version in &pkg.versions {
            if version.version.trim().is_empty() {
                return Err(AppError::Validation(format!(
                    "package '{}' has an empty version string",
                    pkg.id
                )));
            }
            if let Some(url) = &version.download_url {
                if !url.starts_with("https://") {
                    return Err(AppError::Validation(format!(
                        "package '{}' version '{}' has a non-HTTPS download URL",
                        pkg.id, version.version
                    )));
                }
            }
            for asset in &version.assets {
                if !asset.url.starts_with("https://") {
                    return Err(AppError::Validation(format!(
                        "package '{}' version '{}' has a non-HTTPS asset URL",
                        pkg.id, version.version
                    )));
                }
                if pkg.installation_method == InstallationMethod::Archive {
                    let checksum = asset.checksum.as_deref().map(normalize_checksum);
                    match checksum {
                        Some(c) if SHA256_RE.is_match(&c) => {}
                        _ => {
                            return Err(AppError::Validation(format!(
                                "package '{}' version '{}' asset '{}' requires a valid SHA-256 checksum",
                                pkg.id, version.version, asset.url
                            )));
                        }
                    }
                }
            }
            if pkg.installation_method == InstallationMethod::Archive
                && version.assets.is_empty()
                && version.download_url.is_none()
            {
                return Err(AppError::Validation(format!(
                    "archive package '{}' version '{}' has no downloadable asset",
                    pkg.id, version.version
                )));
            }
        }
        if pkg.installation_method == InstallationMethod::WinGet
            && pkg
                .winget_id
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            return Err(AppError::Validation(format!(
                "WinGet package '{}' requires a wingetId",
                pkg.id
            )));
        }
        if let Some(env) = &pkg.environment {
            for var in &env.variables {
                if !ENV_NAME_RE.is_match(&var.name) {
                    return Err(AppError::Validation(format!(
                        "package '{}' has an invalid environment variable name '{}'",
                        pkg.id, var.name
                    )));
                }
            }
        }
        if pkg.platforms.is_empty() {
            return Err(AppError::Validation(format!(
                "package '{}' declares no supported platforms",
                pkg.id
            )));
        }
        Ok(())
    }

    /// Clone all packages.
    pub fn packages(&self) -> Vec<PackageDefinition> {
        self.data
            .read()
            .map(|d| d.packages.clone())
            .unwrap_or_default()
    }

    /// Get a package by id.
    pub fn get(&self, id: &str) -> Option<PackageDefinition> {
        let data = self.data.read().ok()?;
        data.index
            .get(id)
            .and_then(|&i| data.packages.get(i).cloned())
    }

    /// List packages, optionally filtered by category.
    pub fn list(&self, category: Option<PackageCategory>) -> Vec<PackageDefinition> {
        let data = match self.data.read() {
            Ok(d) => d,
            Err(_) => return Vec::new(),
        };
        data.packages
            .iter()
            .filter(|p| category.is_none_or(|c| p.category == c))
            .cloned()
            .collect()
    }

    /// Simple ranked search used by the registry browser/fallback.
    pub fn search(&self, query: &str) -> Vec<PackageDefinition> {
        let data = match self.data.read() {
            Ok(d) => d,
            Err(_) => return Vec::new(),
        };
        let mut scored: Vec<(f64, &PackageDefinition)> = data
            .packages
            .iter()
            .filter_map(|p| {
                let score = [
                    score_text_match(query, p.id.as_str()),
                    score_text_match(query, &p.name),
                    score_text_match(query, &p.description),
                    p.tags
                        .iter()
                        .map(|t| score_text_match(query, t))
                        .fold(0.0_f64, f64::max),
                    p.aliases
                        .iter()
                        .map(|a| score_text_match(query, a))
                        .fold(0.0_f64, f64::max),
                ]
                .into_iter()
                .fold(0.0_f64, f64::max);
                if score > 0.25 {
                    Some((score, p))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
        scored.into_iter().map(|(_, p)| p.clone()).collect()
    }

    /// All profiles.
    pub fn profiles(&self) -> Vec<ProfileDefinition> {
        self.data
            .read()
            .map(|d| d.profiles.clone())
            .unwrap_or_default()
    }

    /// Get a profile by id.
    pub fn profile(&self, id: &str) -> Option<ProfileDefinition> {
        self.data
            .read()
            .ok()?
            .profiles
            .iter()
            .find(|p| p.id == id)
            .cloned()
    }

    pub fn package_count(&self) -> usize {
        self.data.read().map(|d| d.packages.len()).unwrap_or(0)
    }

    pub fn profile_count(&self) -> usize {
        self.data.read().map(|d| d.profiles.len()).unwrap_or(0)
    }

    /// Packages installable on the given platform.
    pub fn list_for_platform(&self, os: OsFamily) -> Vec<PackageDefinition> {
        let arch = crate::types::Architecture::current();
        self.packages()
            .into_iter()
            .filter(|p| p.has_installable_version(os, arch))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalogue_loads_and_validates() {
        let reg = RegistryService::load_embedded().expect("embedded catalogue should load");
        assert!(
            reg.package_count() >= 15,
            "expected a meaningful starter catalogue"
        );
        assert!(reg.profile_count() >= 7);
        assert!(reg.get("ripgrep").is_some());
        assert!(reg.get("python").is_some());
        assert!(reg.get("nodejs").is_some());
    }

    #[test]
    fn package_versions_sorted_ascending() {
        let reg = RegistryService::load_embedded().unwrap();
        for pkg in reg.packages() {
            let mut sorted = pkg.versions.clone();
            sorted.sort_by(|a, b| compare_versions(&a.version, &b.version));
            let got: Vec<_> = pkg.versions.iter().map(|v| v.version.clone()).collect();
            let expected: Vec<_> = sorted.iter().map(|v| v.version.clone()).collect();
            assert_eq!(got, expected, "versions of {} should be sorted", pkg.id);
        }
    }

    #[test]
    fn archive_packages_have_checksums_for_current_platform() {
        use crate::types::{Architecture, OsFamily};
        let reg = RegistryService::load_embedded().unwrap();
        for pkg in reg.list(Some(PackageCategory::DeveloperTool)) {
            if pkg.installation_method == InstallationMethod::Archive {
                for v in &pkg.versions {
                    if let Some((_, checksum, _)) =
                        v.resolve_download(OsFamily::Windows, Architecture::X64)
                    {
                        let checksum = checksum.expect("checksum required");
                        assert!(sha_ok(&checksum), "bad checksum on {}", pkg.id);
                    }
                }
            }
        }
    }

    fn sha_ok(raw: &str) -> bool {
        SHA256_RE.is_match(&normalize_checksum(raw))
    }

    #[test]
    fn invalid_package_is_rejected() {
        let mut pkg = RegistryService::load_embedded()
            .unwrap()
            .get("ripgrep")
            .unwrap();
        pkg.versions[0].assets[0].checksum = Some("not-a-checksum".into());
        assert!(RegistryService::validate_package(&pkg).is_err());

        let mut pkg = RegistryService::load_embedded()
            .unwrap()
            .get("python")
            .unwrap();
        pkg.winget_id = Some("".into());
        assert!(RegistryService::validate_package(&pkg).is_err());
    }

    #[test]
    fn search_finds_relevant_packages() {
        let reg = RegistryService::load_embedded().unwrap();
        let hits = reg.search("python");
        assert!(!hits.is_empty());
        assert!(hits.iter().any(|p| p.id.as_str() == "python"));
        let hits = reg.search("ripgrep");
        assert_eq!(hits[0].id.as_str(), "ripgrep");
        let hits = reg.search("rg");
        assert!(hits.iter().any(|p| p.id.as_str() == "ripgrep"));
    }

    #[test]
    fn profiles_reference_valid_packages() {
        let reg = RegistryService::load_embedded().unwrap();
        for profile in reg.profiles() {
            assert!(!profile.packages.is_empty());
            for p in &profile.packages {
                assert!(
                    reg.get(p.package_id.as_str()).is_some(),
                    "profile {} has missing package",
                    profile.id
                );
            }
        }
    }
}

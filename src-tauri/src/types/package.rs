//! Package / registry domain types.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::error::{AppError, Result};

/// Validated package identifier, e.g. `ripgrep`, `python`, `nodejs`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct PackageId(String);

impl<'de> Deserialize<'de> for PackageId {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        PackageId::new(raw).map_err(serde::de::Error::custom)
    }
}

impl PackageId {
    /// Maximum length of a package id.
    pub const MAX_LEN: usize = 80;

    /// Validate and construct a `PackageId`.
    pub fn new(raw: impl Into<String>) -> Result<Self> {
        let raw = raw.into();
        let trimmed = raw.trim().to_ascii_lowercase();
        let valid = !trimmed.is_empty()
            && trimmed.len() <= Self::MAX_LEN
            && trimmed
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && trimmed.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-')
            })
            && !trimmed.contains("..");
        if valid {
            Ok(Self(trimmed))
        } else {
            Err(AppError::Validation(format!(
                "invalid package id '{raw}': must be 1-{} chars of [a-z0-9._-], starting alphanumeric",
                Self::MAX_LEN
            )))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for PackageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for PackageId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::borrow::Borrow<str> for PackageId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl std::str::FromStr for PackageId {
    type Err = AppError;

    fn from_str(s: &str) -> Result<Self> {
        Self::new(s)
    }
}

impl TryFrom<String> for PackageId {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self> {
        Self::new(value)
    }
}

/// Target operating system family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OsFamily {
    Windows,
    Macos,
    Linux,
}

impl OsFamily {
    pub const fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            OsFamily::Windows
        }
        #[cfg(target_os = "macos")]
        {
            OsFamily::Macos
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            OsFamily::Linux
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            OsFamily::Windows => "Windows",
            OsFamily::Macos => "macOS",
            OsFamily::Linux => "Linux",
        }
    }
}

/// CPU architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Architecture {
    X64,
    X86,
    Arm64,
}

impl Architecture {
    pub const fn current() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            Architecture::X64
        }
        #[cfg(target_arch = "x86")]
        {
            Architecture::X86
        }
        #[cfg(target_arch = "aarch64")]
        {
            Architecture::Arm64
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64")))]
        {
            Architecture::X64
        }
    }
}

/// Package category used for grouping and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PackageCategory {
    Language,
    Runtime,
    Framework,
    Database,
    Compiler,
    BuildTool,
    DeveloperTool,
    Utility,
}

impl PackageCategory {
    pub const ALL: [PackageCategory; 8] = [
        PackageCategory::Language,
        PackageCategory::Runtime,
        PackageCategory::Framework,
        PackageCategory::Database,
        PackageCategory::Compiler,
        PackageCategory::BuildTool,
        PackageCategory::DeveloperTool,
        PackageCategory::Utility,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            PackageCategory::Language => "Language",
            PackageCategory::Runtime => "Runtime",
            PackageCategory::Framework => "Framework",
            PackageCategory::Database => "Database",
            PackageCategory::Compiler => "Compiler",
            PackageCategory::BuildTool => "Build Tool",
            PackageCategory::DeveloperTool => "Developer Tool",
            PackageCategory::Utility => "Utility",
        }
    }
}

/// How a package is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum InstallationMethod {
    #[serde(rename = "winget")]
    WinGet,
    #[serde(rename = "archive")]
    Archive,
    #[serde(rename = "officialInstaller")]
    OfficialInstaller,
    #[serde(rename = "projectRecipe")]
    ProjectRecipe,
    #[default]
    #[serde(rename = "auto")]
    Auto,
}

impl InstallationMethod {
    pub const fn label(self) -> &'static str {
        match self {
            InstallationMethod::WinGet => "WinGet",
            InstallationMethod::Archive => "Archive",
            InstallationMethod::OfficialInstaller => "Official Installer",
            InstallationMethod::ProjectRecipe => "Project Recipe",
            InstallationMethod::Auto => "Auto",
        }
    }
}

/// A platform-specific downloadable asset for a version.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VersionAsset {
    pub os: OsFamily,
    pub arch: Architecture,
    pub url: String,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
}

/// A specific version of a package.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryVersion {
    pub version: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub assets: Vec<VersionAsset>,
}

impl RegistryVersion {
    /// Find the asset for the given OS/architecture, if assets are specified.
    pub fn asset_for(&self, os: OsFamily, arch: Architecture) -> Option<&VersionAsset> {
        self.assets.iter().find(|a| a.os == os && a.arch == arch)
    }

    /// Resolve download information for the given platform.
    /// Returns `(url, checksum, size_bytes)`.
    pub fn resolve_download(
        &self,
        os: OsFamily,
        arch: Architecture,
    ) -> Option<(String, Option<String>, Option<u64>)> {
        if let Some(asset) = self.asset_for(os, arch) {
            return Some((asset.url.clone(), asset.checksum.clone(), asset.size_bytes));
        }
        // Fall back to generic download_url only when no assets are declared at all.
        if self.assets.is_empty() {
            let url = self.download_url.clone()?;
            return Some((url, self.checksum.clone(), self.size_bytes));
        }
        None
    }

    /// Whether the version supports the given platform.
    pub fn supports(&self, os: OsFamily, arch: Architecture) -> bool {
        if self.assets.is_empty() {
            self.download_url.is_some()
        } else {
            self.asset_for(os, arch).is_some()
        }
    }
}

/// Kind of dependency relationship.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DependencyKind {
    Required,
    Optional,
}

/// A dependency on another package.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyDefinition {
    pub package_id: PackageId,
    #[serde(default = "default_dependency_kind")]
    pub kind: DependencyKind,
    #[serde(default)]
    pub version_constraint: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

fn default_dependency_kind() -> DependencyKind {
    DependencyKind::Required
}

/// Environment variable scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EnvScope {
    User,
    System,
}

impl EnvScope {
    pub const fn label(self) -> &'static str {
        match self {
            EnvScope::User => "User",
            EnvScope::System => "System",
        }
    }
}

/// An environment variable set by a package install.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvVariable {
    pub name: String,
    pub value: String,
    #[serde(default = "default_env_scope")]
    pub scope: EnvScope,
}

fn default_env_scope() -> EnvScope {
    EnvScope::User
}

/// Hints used to detect an existing installation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectionSpec {
    /// Command lines to probe, e.g. `["rg --version"]`.
    #[serde(default)]
    pub commands: Vec<String>,
    /// File paths (templates) whose presence indicates installation.
    #[serde(default)]
    pub paths: Vec<String>,
    /// Registry key paths, e.g. `HKLM\Software\Python\PythonCore\3.13`.
    #[serde(default)]
    pub registry_keys: Vec<String>,
    /// Windows service names.
    #[serde(default)]
    pub services: Vec<String>,
}

/// Environment changes applied after installation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentSpec {
    /// PATH entries; `{install_dir}` is replaced with the versioned install dir.
    #[serde(default)]
    pub path_entries: Vec<String>,
    /// Optional PATH overrides for Unix platforms (macOS/Linux) when layouts differ.
    #[serde(default)]
    pub unix_path_entries: Option<Vec<String>>,
    #[serde(default)]
    pub variables: Vec<EnvVariable>,
}

impl EnvironmentSpec {
    /// PATH entry templates effective for the given OS.
    pub fn path_entries_for(&self, os: OsFamily) -> &[String] {
        match (os, &self.unix_path_entries) {
            (OsFamily::Windows, _) | (_, None) => &self.path_entries,
            (_, Some(unix)) => unix,
        }
    }
}

/// A verification command check.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationCommand {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub expected_output: Option<String>,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

fn default_timeout_ms() -> u64 {
    5000
}

/// Spec describing how to verify an installation is functional.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationSpec {
    #[serde(default)]
    pub commands: Vec<VerificationCommand>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub registry_keys: Vec<String>,
    #[serde(default)]
    pub services: Vec<String>,
}

/// A curated package definition from the registry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageDefinition {
    pub id: PackageId,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub category: PackageCategory,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    pub versions: Vec<RegistryVersion>,
    #[serde(default)]
    pub dependencies: Vec<DependencyDefinition>,
    #[serde(default)]
    pub detection: DetectionSpec,
    #[serde(default)]
    pub environment: Option<EnvironmentSpec>,
    #[serde(default)]
    pub verification: VerificationSpec,
    #[serde(default)]
    pub installation_method: InstallationMethod,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_platforms")]
    pub platforms: Vec<OsFamily>,
    #[serde(default = "default_architectures")]
    pub architectures: Vec<Architecture>,
    #[serde(default)]
    pub requires_admin: bool,
    #[serde(default)]
    pub requires_restart: bool,
    #[serde(default)]
    pub winget_id: Option<String>,
    #[serde(default)]
    pub installer_args: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub bundled: bool,
}

fn default_platforms() -> Vec<OsFamily> {
    vec![OsFamily::Windows, OsFamily::Macos, OsFamily::Linux]
}

fn default_architectures() -> Vec<Architecture> {
    vec![Architecture::X64, Architecture::Arm64]
}

impl PackageDefinition {
    /// Default version: the one marked `is_default`, otherwise the highest version.
    pub fn default_version(&self) -> Option<&RegistryVersion> {
        self.versions
            .iter()
            .find(|v| v.is_default)
            .or_else(|| self.versions.last())
    }

    /// Find a specific version by string.
    pub fn version(&self, version: &str) -> Option<&RegistryVersion> {
        self.versions
            .iter()
            .find(|v| crate::utils::version::versions_equal(&v.version, version))
            .or_else(|| self.versions.iter().find(|v| v.version == version))
    }

    /// Returns true when the package explicitly supports the OS/arch.
    pub fn supports_platform(&self, os: OsFamily, arch: Architecture) -> bool {
        self.platforms.contains(&os) && self.architectures.contains(&arch)
    }

    /// Whether any version can be installed on the given platform.
    pub fn has_installable_version(&self, os: OsFamily, arch: Architecture) -> bool {
        if !self.supports_platform(os, arch) {
            return false;
        }
        match self.installation_method {
            InstallationMethod::WinGet => os == OsFamily::Windows && self.winget_id.is_some(),
            InstallationMethod::Archive => self
                .versions
                .iter()
                .any(|v| v.supports(os, arch) && !v.assets.is_empty()),
            InstallationMethod::OfficialInstaller => os == OsFamily::Windows,
            InstallationMethod::ProjectRecipe | InstallationMethod::Auto => true,
        }
    }
}

/// Normalize a checksum string (`sha256:abc...` -> `abc...` lowercase).
pub fn normalize_checksum(raw: &str) -> String {
    raw.trim()
        .strip_prefix("sha256:")
        .unwrap_or(raw.trim())
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_id_validation() {
        assert!(PackageId::new("ripgrep").is_ok());
        assert!(PackageId::new("Rust-Tool_2").is_ok());
        let id = PackageId::new(" Python ").unwrap();
        assert_eq!(id.as_str(), "python");
        assert!(PackageId::new("").is_err());
        assert!(PackageId::new("-bad").is_err());
        assert!(PackageId::new("has space").is_err());
        assert!(PackageId::new("a..b").is_err());
        assert!(PackageId::new("x".repeat(81)).is_err());
    }

    #[test]
    fn checksum_normalization() {
        assert_eq!(normalize_checksum("sha256:AB12"), "ab12");
        assert_eq!(normalize_checksum(" ab12 "), "ab12");
    }

    #[test]
    fn resolve_download_prefers_matching_asset() {
        let v = RegistryVersion {
            version: "1.0.0".into(),
            is_default: true,
            release_date: None,
            download_url: Some("https://example.com/fallback.zip".into()),
            checksum: Some("sha256:aa".into()),
            size_bytes: None,
            assets: vec![VersionAsset {
                os: OsFamily::Windows,
                arch: Architecture::X64,
                url: "https://example.com/win.zip".into(),
                checksum: Some("sha256:bb".into()),
                size_bytes: Some(10),
            }],
        };
        let win = v
            .resolve_download(OsFamily::Windows, Architecture::X64)
            .unwrap();
        assert_eq!(win.0, "https://example.com/win.zip");
        assert!(v
            .resolve_download(OsFamily::Linux, Architecture::X64)
            .is_none());
        assert!(v.supports(OsFamily::Windows, Architecture::X64));
        assert!(!v.supports(OsFamily::Linux, Architecture::X64));
    }
}

//! Profile definitions (bundled package sets).

use serde::{Deserialize, Serialize};

use super::package::PackageId;

/// A package reference inside a profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePackage {
    pub package_id: PackageId,
    #[serde(default)]
    pub optional: bool,
}

/// A named set of packages (e.g. "Python Development").
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub packages: Vec<ProfilePackage>,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

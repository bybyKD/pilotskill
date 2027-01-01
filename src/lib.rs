//! Local discovery and search for Codex skill metadata.
pub mod adapters;
pub mod bundles;
pub mod discovery;
pub mod evidence;
pub mod registry;
pub mod routing;

pub mod installer;

pub mod benchmark;

pub mod dashboard;
pub mod manager;
pub mod marketplace;
pub mod profiles;
pub mod sources;
pub mod ui;
pub mod web;

/// Resolve the current user's home on Unix and Windows.
pub fn user_home() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    home.filter(|value| !value.is_empty()).map(Into::into)
}

//! Local adapters for Codex. No configuration is installed by these modules.
pub mod hooks;
pub mod mcp;

use crate::discovery::scope_key;
use crate::routing::Relations;
use anyhow::{Context, Result, ensure};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct AdapterConfig {
    pub db: PathBuf,
    pub cwd: Option<PathBuf>,
    pub roots: Vec<PathBuf>,
    pub defaults: bool,
    pub home: Option<PathBuf>,
    pub relations: Option<PathBuf>,
    pub record: bool,
}

impl AdapterConfig {
    pub fn scope(&self, event_cwd: Option<&str>) -> Result<String> {
        let cwd = match (&self.cwd, event_cwd) {
            (Some(path), _) => path.clone(),
            (None, Some(path)) => {
                let path = PathBuf::from(path);
                ensure!(
                    path.is_absolute(),
                    "event working directory must be absolute"
                );
                path
            }
            (None, None) => std::env::current_dir()?,
        };
        ensure!(cwd.is_dir(), "working directory is unavailable");
        scope_key(&cwd, self.defaults, &self.roots, self.home.as_deref())
    }

    pub fn relations(&self) -> Result<Relations> {
        load_relations(self.relations.as_deref())
    }
}

pub fn load_relations(path: Option<&Path>) -> Result<Relations> {
    let Some(path) = path else {
        return Ok(Relations::default());
    };
    ensure!(
        std::fs::metadata(path)?.is_file(),
        "relations must be a regular file"
    );
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(65_537)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 65_536, "relations file exceeds 65536 bytes");
    let relations: Relations = serde_json::from_slice(&bytes).context("parse relations JSON")?;
    relations.validate()?;
    Ok(relations)
}

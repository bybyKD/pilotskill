//! Shareable, revision-pinned profiles for bundled skills.
use crate::{bundles, discovery::hash};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    name: String,
    revision: String,
    fingerprint: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    format: u32,
    name: String,
    skills: Vec<Pin>,
}

pub fn export(preset: &str, output: &Path) -> Result<()> {
    let preset = bundles::presets()
        .into_iter()
        .find(|p| p.name == preset)
        .context("unknown preset")?;
    let catalog = bundles::catalog()?;
    let mut skills = Vec::new();
    for name in preset.skills {
        let skill = catalog
            .iter()
            .find(|s| s.name == *name)
            .context("missing catalog skill")?;
        skills.push(Pin {
            name: skill.name.clone(),
            revision: skill.revision.clone(),
            fingerprint: bundles::fingerprint(name)?,
        });
    }
    let profile = Profile {
        format: 1,
        name: preset.name.into(),
        skills,
    };
    let bytes = serde_json::to_vec_pretty(&profile)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .context("profile file must be new")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}

pub fn apply(
    file: &Path,
    root: &Path,
    approval: Option<&str>,
    yes: bool,
) -> Result<serde_json::Value> {
    ensure!(
        fs::symlink_metadata(file)?.is_file(),
        "profile must be a regular file"
    );
    ensure!(fs::metadata(file)?.len() <= 65_536, "profile too large");
    let profile: Profile = serde_json::from_slice(&fs::read(file)?)?;
    ensure!(
        profile.format == 1 && !profile.skills.is_empty() && profile.skills.len() <= 100,
        "invalid profile"
    );
    let catalog = bundles::catalog()?;
    let mut names = std::collections::BTreeSet::new();
    let mut plans = Vec::new();
    for pin in &profile.skills {
        ensure!(names.insert(&pin.name), "duplicate profile skill");
        ensure!(
            catalog
                .iter()
                .any(|s| s.name == pin.name && s.revision == pin.revision),
            "profile revision unavailable: {}",
            pin.name
        );
        ensure!(
            bundles::fingerprint(&pin.name)? == pin.fingerprint,
            "profile content differs: {}",
            pin.name
        );
        plans.push((
            pin.name.clone(),
            bundles::plan(bundles::Action::Install, &pin.name, root)?,
        ));
    }
    let encoded = serde_json::to_vec(&plans)?;
    let digest = hash(&encoded);
    if let Some(given) = approval {
        ensure!(given == digest, "profile preview changed");
    }
    if yes || approval.is_some() {
        // Every plan is checked before writes. Each skill has its own drift check.
        for (name, plan) in &plans {
            if let Some(hash) = &plan.approval {
                bundles::execute(bundles::Action::Install, name, root, hash)?;
            }
        }
    }
    Ok(
        serde_json::json!({"name":profile.name, "plans":plans, "approval":digest, "applied":yes || approval.is_some()}),
    )
}

//! Curated catalog and review submission links. Submission never posts automatically.
use crate::{bundles, sources};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    pub source: sources::Source,
    pub description: String,
    pub license: String,
    pub reviewed_by: String,
}

pub fn listings() -> Result<Vec<Listing>> {
    let entries: Vec<Listing> = serde_json::from_str(include_str!("../marketplace/reviewed.json"))?;
    let mut aliases = std::collections::BTreeSet::new();
    for entry in &entries {
        sources::validate(&entry.source)?;
        ensure!(
            entry.source.reference.len() == 40
                && entry
                    .source
                    .reference
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit()),
            "marketplace entries must pin a commit"
        );
        ensure!(
            matches!(
                entry.license.as_str(),
                "MIT" | "Apache-2.0" | "BSD-2-Clause" | "BSD-3-Clause"
            ),
            "unsupported listing license"
        );
        ensure!(
            !entry.reviewed_by.trim().is_empty() && !entry.description.trim().is_empty(),
            "missing review information"
        );
        ensure!(
            aliases.insert(&entry.source.alias),
            "duplicate listing alias"
        );
    }
    Ok(entries)
}

pub fn search(query: &str) -> Result<serde_json::Value> {
    let q = query.to_lowercase();
    let bundled: Vec<_> = bundles::catalog()?
        .into_iter()
        .filter(|s| {
            format!("{} {} {}", s.name, s.pack, s.license)
                .to_lowercase()
                .contains(&q)
        })
        .collect();
    let reviewed: Vec<_> = listings()?
        .into_iter()
        .filter(|s| {
            format!(
                "{} {} {}",
                s.source.alias, s.source.repository, s.description
            )
            .to_lowercase()
            .contains(&q)
        })
        .collect();
    Ok(serde_json::json!({"bundled": bundled, "reviewed": reviewed}))
}

pub fn listing(alias: &str) -> Result<Listing> {
    listings()?
        .into_iter()
        .find(|l| l.source.alias == alias)
        .context("unknown reviewed listing")
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

pub fn submission(repository: &str, path: &str, reference: &str) -> Result<String> {
    let source = sources::Source {
        alias: "submission".into(),
        repository: repository.into(),
        path: path.into(),
        reference: reference.into(),
    };
    sources::validate(&source)?;
    ensure!(
        reference.len() == 40 && reference.bytes().all(|b| b.is_ascii_hexdigit()),
        "submission must pin a full commit SHA"
    );
    let body = format!(
        "Repository: https://github.com/{repository}\nSkill path: {path}\nCommit: {reference}\n\nLicense: \n\nDescribe the skill and its intended use:\n\n- [ ] I have checked redistribution rights.\n- [ ] I have reviewed scripts and external dependencies.\n"
    );
    Ok(format!(
        "https://github.com/bybyKD/pilotskill/issues/new?template=skill-submission.md&title={}&body={}",
        encode(&format!("Skill submission: {repository}")),
        encode(&body)
    ))
}

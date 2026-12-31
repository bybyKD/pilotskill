//! Version-pinned, opt-in third-party skill bundles.
use crate::discovery::hash;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/bundle_files.rs"));

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Skill {
    pub name: String,
    pub pack: String,
    pub source: String,
    pub revision: String,
    pub license: String,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Install,
    Uninstall,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub action: Action,
    pub skills_dir: PathBuf,
    pub entries: Vec<Entry>,
    pub approval: Option<String>,
}

pub fn catalog() -> Result<Vec<Skill>> {
    Ok(serde_json::from_str(include_str!(
        "../bundles/catalog.json"
    ))?)
}

pub fn fingerprint(name: &str) -> Result<String> {
    let skill = catalog()?
        .into_iter()
        .find(|s| s.name == name)
        .context("unknown bundled skill")?;
    let files = expected(&skill)?;
    Ok(hash(&serde_json::to_vec(&files)?))
}

pub fn skill_document(name: &str) -> Result<&'static [u8]> {
    let path = format!("{name}/SKILL.md");
    FILES
        .iter()
        .find(|(p, _)| *p == path)
        .map(|(_, bytes)| *bytes)
        .context("unknown bundled skill")
}

fn expected(skill: &Skill) -> Result<BTreeMap<String, Vec<u8>>> {
    let prefix = format!("{}/", skill.name);
    let mut files = BTreeMap::new();
    for (path, bytes) in FILES {
        if let Some(relative) = path.strip_prefix(&prefix) {
            files.insert(relative.to_owned(), bytes.to_vec());
        }
    }
    ensure!(
        files.contains_key("SKILL.md")
            && (files.contains_key("LICENSE.upstream") || files.contains_key("LICENSE.txt")),
        "invalid embedded skill"
    );
    files.insert(
        "PILOTSKILL-SOURCE.json".into(),
        serde_json::to_vec_pretty(skill)?,
    );
    Ok(files)
}

// Existing symlinks at the destination are never followed. Resolve system-level
// ancestors (such as macOS /var) before planning.
pub(crate) fn resolve_root(path: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    ensure!(
        !absolute
            .components()
            .any(|c| matches!(c, Component::ParentDir)),
        "skills directory cannot contain .."
    );
    if let Ok(meta) = fs::symlink_metadata(&absolute) {
        ensure!(
            !meta.file_type().is_symlink() && meta.is_dir(),
            "skills directory must be a real directory"
        );
    }
    let mut current = absolute.as_path();
    let mut tail = Vec::new();
    while !current.exists() {
        ensure!(
            fs::symlink_metadata(current).is_err(),
            "dangling symlink in skills directory"
        );
        tail.push(
            current
                .file_name()
                .context("invalid skills directory")?
                .to_owned(),
        );
        current = current.parent().context("invalid skills directory")?;
    }
    let mut result = current.canonicalize()?;
    ensure!(
        result.is_dir(),
        "skills directory ancestor is not a directory"
    );
    for part in tail.iter().rev() {
        result.push(part);
    }
    Ok(result)
}

fn inspect_dir(
    root: &Path,
    dir: &Path,
    files: &BTreeMap<String, Vec<u8>>,
    seen: &mut BTreeSet<String>,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        ensure!(!kind.is_symlink(), "symlink in skill directory");
        let rel = path
            .strip_prefix(root)?
            .to_str()
            .context("non-UTF-8 skill path")?
            .replace('\\', "/");
        if kind.is_dir() {
            let prefix = format!("{rel}/");
            ensure!(
                files.keys().any(|f| f.starts_with(&prefix)),
                "unmanaged directory"
            );
            inspect_dir(root, &path, files, seen)?;
        } else {
            ensure!(kind.is_file(), "non-regular skill file");
            let bytes = files.get(&rel).context("unmanaged file")?;
            ensure!(
                fs::metadata(&path)?.len() == bytes.len() as u64 && fs::read(&path)? == *bytes,
                "skill file changed"
            );
            #[cfg(unix)]
            if rel == "scripts/playwright_cli.sh" {
                use std::os::unix::fs::PermissionsExt;
                ensure!(
                    fs::metadata(&path)?.permissions().mode() & 0o111 != 0,
                    "wrapper mode changed"
                );
            }
            seen.insert(rel);
        }
    }
    Ok(())
}

fn matches(path: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Ok(false);
    }
    let mut seen = BTreeSet::new();
    Ok(inspect_dir(path, path, files, &mut seen).is_ok() && seen.len() == files.len())
}

#[derive(Debug, Serialize)]
pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub skills: &'static [&'static str],
}

pub fn presets() -> Vec<Preset> {
    vec![
        Preset {
            name: "rust-dev",
            description: "Rust implementation, debugging, testing and review",
            skills: &[
                "tdd",
                "diagnosing-bugs",
                "code-review",
                "codebase-design",
                "domain-modeling",
                "cli-creator",
            ],
        },
        Preset {
            name: "web-dev",
            description: "Web implementation, browser checks and security",
            skills: &[
                "tdd",
                "diagnosing-bugs",
                "code-review",
                "prototype",
                "playwright",
                "security-best-practices",
            ],
        },
        Preset {
            name: "backend-dev",
            description: "Backend implementation, tests and security",
            skills: &[
                "tdd",
                "diagnosing-bugs",
                "code-review",
                "domain-modeling",
                "security-best-practices",
            ],
        },
        Preset {
            name: "security-review",
            description: "Security reviews and threat modeling",
            skills: &[
                "security-best-practices",
                "security-threat-model",
                "code-review",
            ],
        },
        Preset {
            name: "design-dev",
            description: "Explore interaction designs and research requirements",
            skills: &["prototype", "research", "to-spec", "code-review"],
        },
        Preset {
            name: "docs-writing",
            description: "Agent documentation, PDFs and research",
            skills: &["writing-for-agents", "pdf", "research", "to-spec"],
        },
        Preset {
            name: "lean-dev",
            description: "Lean implementation and review",
            skills: &[
                "ponytail",
                "ponytail-audit",
                "ponytail-review",
                "tdd",
                "code-review",
            ],
        },
        Preset {
            name: "product-planning",
            description: "Explore requirements and break down work",
            skills: &[
                "grilling",
                "grill-with-docs",
                "to-spec",
                "to-tickets",
                "domain-modeling",
            ],
        },
    ]
}

fn selection(name: &str) -> Result<Vec<Skill>> {
    let catalog = catalog()?;
    let preset = presets().into_iter().find(|p| p.name == name);
    if let Some(preset) = &preset {
        ensure!(
            preset
                .skills
                .iter()
                .all(|name| catalog.iter().any(|s| s.name == *name)),
            "invalid bundled preset"
        );
    }
    let skills: Vec<_> = catalog
        .into_iter()
        .filter(|s| {
            name == "all"
                || s.pack == name
                || s.name == name
                || preset
                    .as_ref()
                    .is_some_and(|p| p.skills.contains(&s.name.as_str()))
        })
        .collect();
    ensure!(
        !skills.is_empty(),
        "unknown skill, pack or preset: {name}; run pilotskill skills packs or pilotskill skills presets"
    );
    Ok(skills)
}

pub fn plan(action: Action, name: &str, dir: &Path) -> Result<Plan> {
    let root = resolve_root(dir)?;
    let skills = selection(name)?;
    let mut entries = Vec::new();
    let mut fingerprints = Vec::new();
    for skill in skills {
        let path = root.join(&skill.name);
        let files = expected(&skill)?;
        let exists = fs::symlink_metadata(&path).is_ok();
        let same = exists && matches(&path, &files)?;
        let status = match (action, exists, same) {
            (Action::Install, false, _) => "install",
            (Action::Install, true, true) => "already installed",
            (Action::Uninstall, true, true) => "remove",
            (Action::Uninstall, false, _) => "not installed",
            _ => "skipped: existing or modified files",
        };
        fingerprints.push((
            skill.name.clone(),
            files
                .iter()
                .map(|(p, b)| (p.clone(), hash(b)))
                .collect::<Vec<_>>(),
        ));
        entries.push(Entry {
            name: skill.name,
            status: status.into(),
        });
    }
    let changes = entries
        .iter()
        .any(|e| e.status == "install" || e.status == "remove");
    let approval = if !changes {
        None
    } else {
        Some(hash(&serde_json::to_vec(&(
            action,
            &root,
            &entries,
            fingerprints,
        ))?))
    };
    Ok(Plan {
        action,
        skills_dir: root,
        entries,
        approval,
    })
}

fn install(path: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    fs::create_dir(path).context("create skill directory without overwriting")?;
    let mut created = Vec::new();
    let result = (|| -> Result<()> {
        for (relative, bytes) in files {
            let file = path.join(relative);
            fs::create_dir_all(file.parent().context("invalid bundle path")?)?;
            let mut handle = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&file)?;
            created.push(file);
            handle.write_all(bytes)?;
            #[cfg(unix)]
            if relative == "scripts/playwright_cli.sh" {
                use std::os::unix::fs::PermissionsExt;
                handle.set_permissions(fs::Permissions::from_mode(0o755))?;
            }
            handle.sync_all()?;
        }
        Ok(())
    })();
    if result.is_err() {
        for file in created.iter().rev() {
            let _ = fs::remove_file(file);
        }
        remove_empty_dirs(path, files);
    }
    result
}

fn remove_empty_dirs(path: &Path, files: &BTreeMap<String, Vec<u8>>) {
    let mut dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for relative in files.keys() {
        let full = path.join(relative);
        for dir in full.parent().into_iter().flat_map(|p| p.ancestors()) {
            if dir == path {
                break;
            }
            dirs.insert(dir.to_owned());
        }
    }
    for dir in dirs.iter().rev() {
        let _ = fs::remove_dir(dir);
    }
    let _ = fs::remove_dir(path);
}

pub fn execute(action: Action, name: &str, dir: &Path, approval: &str) -> Result<()> {
    let plan = plan(action, name, dir)?;
    ensure!(
        plan.approval.as_deref() == Some(approval),
        "approval missing, stale, or blocked; preview again"
    );
    let skills = selection(name)?;
    match action {
        Action::Install => {
            fs::create_dir_all(&plan.skills_dir)?;
            ensure!(
                resolve_root(&plan.skills_dir)? == plan.skills_dir,
                "skills directory changed"
            );
            let mut installed = Vec::new();
            for skill in &skills {
                if !plan
                    .entries
                    .iter()
                    .any(|e| e.name == skill.name && e.status == "install")
                {
                    continue;
                }
                let path = plan.skills_dir.join(&skill.name);
                let files = expected(skill)?;
                if let Err(error) = install(&path, &files) {
                    for prior in installed.iter().rev() {
                        let prior: &Skill = prior;
                        let dir = plan.skills_dir.join(&prior.name);
                        let files = expected(prior)?;
                        if matches(&dir, &files)? {
                            for rel in files.keys() {
                                fs::remove_file(dir.join(rel))?;
                            }
                            remove_empty_dirs(&dir, &files);
                        }
                    }
                    return Err(error);
                }
                installed.push(skill.clone());
            }
        }
        Action::Uninstall => {
            for skill in &skills {
                if !plan
                    .entries
                    .iter()
                    .any(|e| e.name == skill.name && e.status == "remove")
                {
                    continue;
                }
                let path = plan.skills_dir.join(&skill.name);
                let files = expected(skill)?;
                ensure!(
                    matches(&path, &files)?,
                    "skill changed before removal: {}",
                    skill.name
                );
                for relative in files.keys() {
                    fs::remove_file(path.join(relative))?;
                }
                remove_empty_dirs(&path, &files);
            }
        }
    }
    Ok(())
}

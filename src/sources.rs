//! Explicitly trusted GitHub sources. Fetches never check out or execute code.
use crate::discovery::hash;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub alias: String,
    pub repository: String,
    pub path: String,
    pub reference: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sources {
    pub sources: Vec<Source>,
}

fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
        && s != "."
        && s != ".."
        && !s.starts_with('.')
}

fn path_part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s != "."
        && s != ".."
        && !s.eq_ignore_ascii_case(".git")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

pub fn validate(s: &Source) -> Result<()> {
    ensure!(slug(&s.alias), "invalid source alias");
    let parts: Vec<_> = s.repository.split('/').collect();
    ensure!(
        parts.len() == 2 && parts.iter().all(|p| slug(p)),
        "repository must be owner/repo"
    );
    ensure!(
        !s.path.is_empty() && s.path.split('/').all(path_part),
        "invalid skill path"
    );
    ensure!(
        !s.reference.is_empty() && s.reference.len() <= 100 && s.reference.split('/').all(slug),
        "invalid Git reference"
    );
    Ok(())
}

pub fn state_dir(override_dir: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = override_dir {
        return Ok(path.to_owned());
    }
    if let Some(path) = std::env::var_os("PILOTSKILL_STATE_DIR") {
        return Ok(path.into());
    }
    Ok(crate::user_home()
        .context("user home is not set")?
        .join(".config/pilotskill"))
}

pub fn load(dir: &Path) -> Result<Sources> {
    let path = dir.join("sources.json");
    if !path.try_exists()? {
        return Ok(Sources::default());
    }
    ensure!(
        fs::symlink_metadata(&path)?.is_file(),
        "source settings must be a regular file"
    );
    let bytes = fs::read(&path)?;
    ensure!(bytes.len() <= 1_048_576, "source settings too large");
    let data: Sources = serde_json::from_slice(&bytes)?;
    for s in &data.sources {
        validate(s)?;
    }
    Ok(data)
}

pub fn add(dir: &Path, source: Source) -> Result<()> {
    validate(&source)?;
    let mut data = load(dir)?;
    ensure!(
        !data.sources.iter().any(|s| s.alias == source.alias),
        "source alias already exists"
    );
    data.sources.push(source);
    data.sources.sort_by(|a, b| a.alias.cmp(&b.alias));
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, &data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join("sources.json"))?;
    Ok(())
}

pub fn get(dir: &Path, alias: &str) -> Result<Source> {
    load(dir)?
        .sources
        .into_iter()
        .find(|s| s.alias == alias)
        .context("unknown trusted source")
}

#[derive(Clone, Serialize, Deserialize)]
struct FileInfo {
    hash: String,
    executable: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Manifest {
    source: Source,
    commit: String,
    name: String,
    files: BTreeMap<String, FileInfo>,
}

struct Snapshot {
    manifest: Manifest,
    contents: BTreeMap<String, Vec<u8>>,
}

fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_HTTP_LOW_SPEED_LIMIT", "1024")
        .env("GIT_HTTP_LOW_SPEED_TIME", "20")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "protocol.allow=never",
            "-c",
            "protocol.https.allow=always",
            "-C",
        ])
        .arg(dir)
        .args(args)
        .output()
        .context("run git for trusted source")?;
    ensure!(
        output.status.success(),
        "git {} failed: {}",
        args.first().unwrap_or(&""),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output.stdout)
}

fn fetch(source: &Source) -> Result<Snapshot> {
    validate(source)?;
    let temp = tempfile::tempdir()?;
    git(temp.path(), &["init", "--bare", "--quiet"])?;
    let url = format!("https://github.com/{}.git", source.repository);
    git(
        temp.path(),
        &[
            "fetch",
            "--quiet",
            "--depth=1",
            "--no-tags",
            &url,
            &source.reference,
        ],
    )?;
    let commit = String::from_utf8(git(temp.path(), &["rev-parse", "FETCH_HEAD"])?)?
        .trim()
        .to_owned();
    ensure!(
        commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid commit"
    );
    let tree = git(
        temp.path(),
        &["ls-tree", "-r", "-z", &commit, "--", &source.path],
    )?;
    let mut contents = BTreeMap::new();
    let mut files = BTreeMap::new();
    let mut total = 0usize;
    for entry in tree.split(|b| *b == 0).filter(|s| !s.is_empty()) {
        ensure!(files.len() < 256, "source has too many files");
        let entry = std::str::from_utf8(entry)?;
        let (header, path) = entry.split_once('\t').context("invalid git tree")?;
        let mode = header
            .split_whitespace()
            .next()
            .context("invalid git mode")?;
        ensure!(
            mode == "100644" || mode == "100755",
            "symlinks and submodules are not supported"
        );
        let relative = path
            .strip_prefix(&format!("{}/", source.path))
            .context("path outside skill")?;
        ensure!(
            relative.split('/').all(path_part) && relative != ".pilotskill-managed.json",
            "unsafe source path"
        );
        let object = format!("{commit}:{path}");
        let size: usize = String::from_utf8(git(temp.path(), &["cat-file", "-s", &object])?)?
            .trim()
            .parse()?;
        total = total.checked_add(size).context("source too large")?;
        ensure!(
            size <= 1_048_576 && total <= 8_388_608,
            "source exceeds size limits"
        );
        let bytes = git(temp.path(), &["cat-file", "blob", &object])?;
        ensure!(bytes.len() == size, "unexpected source size");
        files.insert(
            relative.to_owned(),
            FileInfo {
                hash: hash(&bytes),
                executable: mode == "100755",
            },
        );
        contents.insert(relative.to_owned(), bytes);
    }
    let document = contents.get("SKILL.md").context("source has no SKILL.md")?;
    ensure!(
        contents.keys().any(|p| p == "LICENSE"
            || p == "LICENSE.md"
            || p == "LICENSE.txt"
            || p == "LICENSE.upstream"),
        "include a license file in the skill directory before importing"
    );
    let text = std::str::from_utf8(document)?;
    let front = text
        .strip_prefix("---\n")
        .and_then(|s| s.split_once("\n---"))
        .context("invalid skill frontmatter")?
        .0;
    #[derive(Deserialize)]
    struct Metadata {
        name: String,
        description: String,
    }
    let meta: Metadata = serde_norway::from_str(front)?;
    ensure!(
        slug(&meta.name) && !meta.description.trim().is_empty(),
        "invalid skill metadata"
    );
    Ok(Snapshot {
        manifest: Manifest {
            source: source.clone(),
            commit,
            name: meta.name,
            files,
        },
        contents,
    })
}

fn manifest_path(dir: &Path) -> PathBuf {
    dir.join(".pilotskill-managed.json")
}

fn unchanged(dir: &Path, manifest: &Manifest) -> Result<bool> {
    fn walk(
        base: &Path,
        dir: &Path,
        found: &mut BTreeMap<String, String>,
        manifest: &Manifest,
    ) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            ensure!(!kind.is_symlink(), "symlink in managed skill");
            if kind.is_dir() {
                let relative = path
                    .strip_prefix(base)?
                    .to_str()
                    .context("invalid directory")?
                    .replace('\\', "/");
                let prefix = format!("{relative}/");
                ensure!(
                    manifest.files.keys().any(|f| f.starts_with(&prefix)),
                    "unmanaged directory"
                );
                walk(base, &path, found, manifest)?;
            } else if kind.is_file() {
                let rel = path
                    .strip_prefix(base)?
                    .to_str()
                    .context("invalid filename")?
                    .replace('\\', "/");
                if rel != ".pilotskill-managed.json" {
                    ensure!(
                        fs::metadata(&path)?.len() <= 1_048_576,
                        "modified file too large"
                    );
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        if let Some(info) = manifest.files.get(&rel) {
                            ensure!(
                                (fs::metadata(&path)?.permissions().mode() & 0o111 != 0)
                                    == info.executable,
                                "managed file mode changed"
                            );
                        }
                    }
                    found.insert(rel, hash(&fs::read(path)?));
                }
            } else {
                anyhow::bail!("unexpected file type");
            }
        }
        Ok(())
    }
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Ok(false);
    }
    let mut found = BTreeMap::new();
    walk(dir, dir, &mut found, manifest)?;
    Ok(found.len() == manifest.files.len()
        && manifest
            .files
            .iter()
            .all(|(k, v)| found.get(k) == Some(&v.hash)))
}

#[derive(Serialize)]
pub struct Check {
    pub alias: String,
    pub name: String,
    pub installed_commit: Option<String>,
    pub upstream_commit: String,
    pub status: String,
    pub changes: Vec<String>,
    pub comparison: String,
    pub approval: Option<String>,
    pub applied: bool,
}

fn inspect(snapshot: &Snapshot, root: &Path) -> Result<Check> {
    let target = root.join(&snapshot.manifest.name);
    let mut installed_commit = None;
    let mut previous_files = BTreeMap::new();
    let mut previous_manifest_hash = None;
    let status = if fs::symlink_metadata(&target).is_err() {
        "not installed"
    } else if !fs::symlink_metadata(&target)?.is_dir() || !manifest_path(&target).is_file() {
        "unmanaged or conflicting"
    } else {
        ensure!(
            fs::symlink_metadata(manifest_path(&target))?.is_file(),
            "unsafe manifest"
        );
        let bytes = fs::read(manifest_path(&target))?;
        ensure!(bytes.len() < 1_048_576, "manifest too large");
        let old: Manifest = serde_json::from_slice(&bytes)?;
        previous_manifest_hash = Some(hash(&bytes));
        ensure!(
            old.name == snapshot.manifest.name && old.source == snapshot.manifest.source,
            "source identity mismatch"
        );
        installed_commit = Some(old.commit.clone());
        previous_files = old.files.clone();
        if !unchanged(&target, &old)? {
            "locally modified"
        } else if old.files.iter().all(|(k, v)| {
            snapshot
                .manifest
                .files
                .get(k)
                .is_some_and(|n| n.hash == v.hash && n.executable == v.executable)
        }) && old.files.len() == snapshot.manifest.files.len()
        {
            "up to date"
        } else {
            "update available"
        }
    };
    let approval = if matches!(status, "not installed" | "update available") {
        Some(hash(&serde_json::to_vec(&(
            &snapshot.manifest,
            root,
            &installed_commit,
            &previous_manifest_hash,
            status,
        ))?))
    } else {
        None
    };
    let mut changes = Vec::new();
    for (path, file) in &snapshot.manifest.files {
        match previous_files.get(path) {
            None => changes.push(format!("added: {path}")),
            Some(old) if old.hash != file.hash || old.executable != file.executable => {
                changes.push(format!("modified: {path}"))
            }
            _ => {}
        }
    }
    for path in previous_files.keys() {
        if !snapshot.manifest.files.contains_key(path) {
            changes.push(format!("removed: {path}"));
        }
    }
    let comparison = match &installed_commit {
        Some(old) => format!(
            "https://github.com/{}/compare/{}...{}",
            snapshot.manifest.source.repository, old, snapshot.manifest.commit
        ),
        None => format!(
            "https://github.com/{}/tree/{}/{}",
            snapshot.manifest.source.repository,
            snapshot.manifest.commit,
            snapshot.manifest.source.path
        ),
    };
    Ok(Check {
        alias: snapshot.manifest.source.alias.clone(),
        name: snapshot.manifest.name.clone(),
        installed_commit,
        upstream_commit: snapshot.manifest.commit.clone(),
        status: status.into(),
        changes,
        comparison,
        approval,
        applied: false,
    })
}

/// Explicit network operation. Applying requires the exact preview hash.
pub fn manage(source: &Source, root: &Path, apply: Option<&str>) -> Result<Check> {
    let root = crate::bundles::resolve_root(root)?;
    let root = root.as_path();
    let snapshot = fetch(source)?;
    apply_snapshot(&snapshot, root, apply)
}

fn apply_snapshot(snapshot: &Snapshot, root: &Path, apply: Option<&str>) -> Result<Check> {
    let mut report = inspect(snapshot, root)?;
    if let Some(approval) = apply {
        ensure!(
            report.approval.as_deref() == Some(approval),
            "approval is stale or installation is blocked"
        );
        fs::create_dir_all(root)?;
        ensure!(
            fs::symlink_metadata(root)?.is_dir(),
            "skills root must be a real directory"
        );
        let stage = tempfile::tempdir_in(root)?;
        let new = stage.path().join("new");
        fs::create_dir(&new)?;
        for (name, bytes) in &snapshot.contents {
            let path = new.join(name);
            fs::create_dir_all(path.parent().context("invalid file path")?)?;
            fs::write(&path, bytes)?;
            #[cfg(unix)]
            if snapshot.manifest.files[name].executable {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
            }
        }
        fs::write(
            manifest_path(&new),
            serde_json::to_vec_pretty(&snapshot.manifest)?,
        )?;
        // Recheck local files before replacing an existing managed directory.
        let current = inspect(snapshot, root)?;
        ensure!(
            current.approval.as_deref() == Some(approval),
            "installation changed during preview"
        );
        let target = root.join(&snapshot.manifest.name);
        let backup = stage.path().join("backup");
        if target.exists() {
            fs::rename(&target, &backup)?;
        }
        if let Err(error) = fs::rename(&new, &target) {
            if backup.exists()
                && let Err(restore_error) = fs::rename(&backup, &target)
            {
                let saved = stage.keep();
                anyhow::bail!(
                    "install failed: {error}; restore failed: {restore_error}; previous skill retained at {}",
                    saved.join("backup").display()
                );
            }
            return Err(error.into());
        }
    }
    report.applied = apply.is_some();
    Ok(report)
}

#[derive(Serialize)]
pub struct BundleCheck {
    pub name: String,
    pub pinned_commit: String,
    pub upstream_commit: String,
    pub status: &'static str,
    pub comparison: String,
}

/// Compare upstream Git trees with the pinned catalog. No skill files are installed.
pub fn check_bundles(selection: Option<&str>) -> Result<Vec<BundleCheck>> {
    use std::collections::BTreeMap;
    let catalog = crate::bundles::catalog()?;
    let selected: Vec<_> = catalog
        .into_iter()
        .filter(|s| selection.is_none_or(|n| n == "all" || n == s.name))
        .collect();
    ensure!(!selected.is_empty(), "unknown bundled skill");
    let mut groups: BTreeMap<(String, String), Vec<(String, String)>> = BTreeMap::new();
    for skill in selected {
        let suffix = skill
            .source
            .strip_prefix("https://github.com/")
            .context("invalid catalog source")?;
        let (repo, path) = suffix
            .split_once("/tree/")
            .context("invalid catalog source")?;
        let (revision, path) = path.split_once('/').context("invalid catalog source")?;
        ensure!(revision == skill.revision, "catalog revision mismatch");
        groups
            .entry((repo.into(), revision.into()))
            .or_default()
            .push((skill.name, path.into()));
    }
    let mut result = Vec::new();
    for ((repo, revision), entries) in groups {
        let temp = tempfile::tempdir()?;
        git(temp.path(), &["init", "--bare", "--quiet"])?;
        let url = format!("https://github.com/{repo}.git");
        git(
            temp.path(),
            &["fetch", "--quiet", "--depth=1", "--no-tags", &url, "HEAD"],
        )?;
        let head = String::from_utf8(git(temp.path(), &["rev-parse", "FETCH_HEAD"])?)?
            .trim()
            .to_owned();
        if head != revision {
            git(
                temp.path(),
                &[
                    "fetch",
                    "--quiet",
                    "--depth=1",
                    "--no-tags",
                    &url,
                    &revision,
                ],
            )?;
        }
        for (name, path) in entries {
            let tree = |commit: &str| -> Result<String> {
                let output = git(temp.path(), &["ls-tree", commit, "--", &path])?;
                Ok(std::str::from_utf8(&output)?
                    .split_whitespace()
                    .nth(2)
                    .unwrap_or("")
                    .to_owned())
            };
            let before = tree(&revision)?;
            let after = tree(&head)?;
            let status = if before.is_empty() {
                "pinned path missing"
            } else if after.is_empty() {
                "removed upstream"
            } else if before == after {
                "unchanged"
            } else {
                "upstream changed"
            };
            result.push(BundleCheck {
                name,
                pinned_commit: revision.clone(),
                upstream_commit: head.clone(),
                status,
                comparison: format!("https://github.com/{repo}/compare/{revision}...{head}"),
            });
        }
    }
    result.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(content: &str, commit: &str) -> Snapshot {
        let source = Source {
            alias: "sample".into(),
            repository: "owner/repo".into(),
            path: "skills/sample".into(),
            reference: "main".into(),
        };
        let contents = BTreeMap::from([
            ("SKILL.md".into(), content.as_bytes().to_vec()),
            ("LICENSE".into(), b"MIT".to_vec()),
        ]);
        let files = contents
            .iter()
            .map(|(name, bytes): (&String, &Vec<u8>)| {
                (
                    name.clone(),
                    FileInfo {
                        hash: hash(bytes),
                        executable: false,
                    },
                )
            })
            .collect();
        Snapshot {
            manifest: Manifest {
                source,
                commit: commit.into(),
                name: "sample".into(),
                files,
            },
            contents,
        }
    }

    #[test]
    fn update_requires_current_approval_and_preserves_local_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("skills");
        let first = snapshot("first", "111");
        let preview = apply_snapshot(&first, &root, None).unwrap();
        assert_eq!(preview.status, "not installed");
        assert!(!root.exists());
        apply_snapshot(&first, &root, preview.approval.as_deref()).unwrap();
        let next = snapshot("second", "222");
        let preview = apply_snapshot(&next, &root, None).unwrap();
        assert_eq!(preview.status, "update available");
        assert!(preview.changes.contains(&"modified: SKILL.md".into()));
        fs::write(root.join("sample/notes.txt"), "local").unwrap();
        let blocked = apply_snapshot(&next, &root, None).unwrap();
        assert_eq!(blocked.status, "locally modified");
        assert!(apply_snapshot(&next, &root, preview.approval.as_deref()).is_err());
        assert_eq!(
            fs::read_to_string(root.join("sample/notes.txt")).unwrap(),
            "local"
        );
        fs::remove_file(root.join("sample/notes.txt")).unwrap();
        let preview = apply_snapshot(&next, &root, None).unwrap();
        apply_snapshot(&next, &root, preview.approval.as_deref()).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("sample/SKILL.md")).unwrap(),
            "second"
        );
        assert_eq!(
            apply_snapshot(&next, &root, None).unwrap().status,
            "up to date"
        );
    }

    #[test]
    fn rejects_unsafe_source_paths() {
        let mut source = snapshot("test", "111").manifest.source;
        for path in [
            "../outside",
            "skills/../../outside",
            "/absolute",
            "skills/.git/config",
        ] {
            source.path = path.into();
            assert!(validate(&source).is_err(), "{path}");
        }
        source.path = "skills/.curated/example".into();
        assert!(validate(&source).is_ok());
    }
}

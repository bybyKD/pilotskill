use super::{
    Change, PENDING, Plan, STATE, Snapshot, State, files, hash, hex_id, managed_path, snapshot,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    id: String,
    previous_pending: Option<String>,
    entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    before_hash: Option<String>,
    before_mode: Option<u32>,
    after_hash: Option<String>,
    after_mode: Option<u32>,
}

pub fn lock(root: &Path) -> Result<File> {
    files::mkdir(root, "skillpilot")?;
    let path = files::safe(root, "skillpilot/lock")?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    file.try_lock()
        .context("another SkillPilot installation operation is running")?;
    Ok(file)
}

pub fn apply(root: &Path, plan: Plan, approval: &str) -> Result<()> {
    apply_inner(root, plan, approval, None)
}

fn apply_inner(
    root: &Path,
    mut plan: Plan,
    approval: &str,
    stop_after: Option<usize>,
) -> Result<()> {
    ensure!(
        read_pending(root)? == plan.pending_before,
        "pending transaction changed"
    );
    ensure!(
        snapshot(root, STATE)? == plan.state_before,
        "installation state changed"
    );
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let id = hash(&serde_json::to_vec(&(approval, now, std::process::id()))?);
    if plan.write_state {
        let state = State {
            active: plan.next_active,
            last_transaction: id.clone(),
        };
        let mut bytes = serde_json::to_vec_pretty(&state)?;
        bytes.push(b'\n');
        plan.changes.push(Change {
            path: STATE.into(),
            before: plan.state_before,
            after: Snapshot::new(bytes, 0o600),
        });
    }
    validate_changes(&plan.changes)?;
    for change in &plan.changes {
        ensure!(
            snapshot(root, &change.path)? == change.before,
            "file changed: {}",
            change.path
        );
    }
    let base = format!("skillpilot/transactions/{id}");
    files::mkdir(root, "skillpilot/transactions")?;
    let dir = files::safe(root, &base)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700).create(&dir)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(&dir)?;
    let mut entries = Vec::new();
    for (index, change) in plan.changes.iter().enumerate() {
        if let Some(bytes) = &change.before.data {
            files::write(
                root,
                &format!("{base}/before-{index}.bin"),
                Some(bytes),
                Some(0o600),
            )?;
        }
        entries.push(Entry {
            path: change.path.clone(),
            before_hash: change.before.digest(),
            before_mode: change.before.mode,
            after_hash: change.after.digest(),
            after_mode: change.after.mode,
        });
    }
    let journal = Journal {
        id: id.clone(),
        previous_pending: plan.pending_before.clone(),
        entries,
    };
    files::write(
        root,
        &format!("{base}/journal.json"),
        Some(&serde_json::to_vec_pretty(&journal)?),
        Some(0o600),
    )?;
    ensure!(
        read_pending(root)? == plan.pending_before,
        "pending transaction changed"
    );
    files::write(root, PENDING, Some(&serde_json::to_vec(&id)?), Some(0o600))?;
    // A failure leaves the journal and pending pointer for an explicit rollback.
    for (index, change) in plan.changes.iter().enumerate() {
        ensure!(
            snapshot(root, &change.path)? == change.before,
            "file changed during installation: {}; review rollback",
            change.path
        );
        files::replace(root, &change.path, &change.after, &change.before)
            .with_context(|| format!("write {}; review rollback if interrupted", change.path))?;
        ensure!(stop_after != Some(index + 1), "simulated interruption");
    }
    match plan.pending_after {
        Some(id) => files::write(root, PENDING, Some(&serde_json::to_vec(&id)?), Some(0o600))?,
        None => files::write(root, PENDING, None, None)?,
    }
    Ok(())
}

pub fn reverse(root: &Path, id: &str, interrupted: bool) -> Result<(Vec<Change>, Option<String>)> {
    ensure!(hex_id(id), "invalid transaction ID");
    let base = format!("skillpilot/transactions/{id}");
    let bytes = files::read(root, &format!("{base}/journal.json"))?
        .context("transaction journal is missing")?;
    let journal: Journal =
        serde_json::from_str(files::text(&bytes)?).context("invalid transaction journal")?;
    ensure!(
        journal.id == id
            && journal.entries.len() <= 8
            && journal.previous_pending.as_deref().is_none_or(hex_id),
        "invalid transaction journal"
    );
    let mut paths = HashSet::new();
    let mut changes = Vec::new();
    for (index, entry) in journal.entries.into_iter().enumerate() {
        ensure!(
            managed_path(&entry.path) && paths.insert(entry.path.clone()),
            "invalid journal path"
        );
        ensure!(
            entry.before_hash.as_deref().is_none_or(hex_id)
                && entry.after_hash.as_deref().is_none_or(hex_id)
                && entry.before_mode.is_none_or(|m| m <= 0o777)
                && entry.after_mode.is_none_or(|m| m <= 0o777),
            "invalid journal metadata"
        );
        let before = if let Some(expected) = entry.before_hash {
            let data = files::read(root, &format!("{base}/before-{index}.bin"))?
                .context("transaction backup is missing")?;
            ensure!(hash(&data) == expected, "transaction backup hash mismatch");
            Snapshot {
                data: Some(data),
                mode: entry.before_mode,
            }
        } else {
            Snapshot::missing()
        };
        let current = snapshot(root, &entry.path)?;
        if interrupted && current == before {
            continue;
        }
        ensure!(
            current.digest() == entry.after_hash && current.mode == entry.after_mode,
            "file changed since transaction: {}; preserve it and resolve drift manually",
            entry.path
        );
        if current != before {
            changes.push(Change {
                path: entry.path,
                before: current,
                after: before,
            });
        }
    }
    Ok((changes, journal.previous_pending))
}

fn validate_changes(changes: &[Change]) -> Result<()> {
    let mut paths = HashSet::new();
    ensure!(changes.len() <= 8, "too many managed changes");
    for change in changes {
        ensure!(
            managed_path(&change.path) && paths.insert(&change.path),
            "invalid managed change"
        );
    }
    Ok(())
}

fn read_pending(root: &Path) -> Result<Option<String>> {
    let Some(bytes) = files::read(root, PENDING)? else {
        return Ok(None);
    };
    let id: String = serde_json::from_str(files::text(&bytes)?)?;
    ensure!(hex_id(&id), "invalid pending transaction ID");
    Ok(Some(id))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::installer::{Action, Installer};

    #[test]
    fn interrupted_install_and_recovery_can_be_recovered() {
        let temp = tempfile::TempDir::new().unwrap();
        let root = temp.path().join("codex");
        fs::create_dir(&root).unwrap();
        let source = temp.path().join("binary");
        fs::write(&source, b"test binary").unwrap();
        fs::write(root.join("config.toml"), "[other]\nvalue = 1\n").unwrap();
        let installer = Installer::new(&root, &source).unwrap();
        let root = installer.root.clone();
        {
            let _lock = lock(&root).unwrap();
            let plan = installer.plan(Action::Install).unwrap();
            let approval = installer.fingerprint(&plan).unwrap();
            assert!(apply_inner(&root, plan, &approval, Some(2)).is_err());
        }
        assert!(installer.pending().unwrap().is_some());
        {
            let _lock = lock(&root).unwrap();
            let plan = installer.plan(Action::Rollback).unwrap();
            let approval = installer.fingerprint(&plan).unwrap();
            assert!(apply_inner(&root, plan, &approval, Some(1)).is_err());
        }
        let preview = installer.preview(Action::Rollback).unwrap();
        installer
            .execute(Action::Rollback, preview.approval.as_deref().unwrap())
            .unwrap();
        assert!(installer.pending().unwrap().is_some());
        let preview = installer.preview(Action::Rollback).unwrap();
        installer
            .execute(Action::Rollback, preview.approval.as_deref().unwrap())
            .unwrap();
        assert!(installer.pending().unwrap().is_none());
        assert_eq!(
            fs::read_to_string(root.join("config.toml")).unwrap(),
            "[other]\nvalue = 1\n"
        );
        assert!(!root.join("hooks.json").exists());
        assert!(!root.join("AGENTS.md").exists());
    }
}

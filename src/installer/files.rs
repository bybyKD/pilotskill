use anyhow::{Context, Result, ensure};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_FILE: u64 = 134_217_728;
static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Resolve existing ancestors without creating anything during preview.
pub fn root_path(path: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.into()
    } else {
        std::env::current_dir()?.join(path)
    };
    ensure!(
        !absolute
            .components()
            .any(|c| matches!(c, Component::ParentDir)),
        "Codex home cannot contain .."
    );
    let mut existing = absolute.as_path();
    let mut suffix = Vec::new();
    while !existing.exists() {
        suffix.push(
            existing
                .file_name()
                .context("invalid Codex home")?
                .to_owned(),
        );
        existing = existing.parent().context("invalid Codex home")?;
    }
    let mut result = existing.canonicalize()?;
    ensure!(result.is_dir(), "Codex home ancestor is not a directory");
    for part in suffix.iter().rev() {
        result.push(part);
    }
    Ok(result)
}

/// Reject symlinks in every managed path component.
pub fn safe(root: &Path, relative: &str) -> Result<PathBuf> {
    match fs::symlink_metadata(root) {
        Ok(meta) => ensure!(
            meta.is_dir() && !meta.file_type().is_symlink() && root.canonicalize()? == root,
            "Codex home changed or is a symlink"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
        Err(error) => return Err(error.into()),
    }
    let rel = Path::new(relative);
    ensure!(
        !relative.is_empty() && rel.components().all(|c| matches!(c, Component::Normal(_))),
        "invalid managed path"
    );
    let mut path = root.to_owned();
    for part in rel.components() {
        path.push(part.as_os_str());
        match fs::symlink_metadata(&path) {
            Ok(meta) => ensure!(
                !meta.file_type().is_symlink(),
                "symlink in managed path: {}",
                path.display()
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(path)
}

pub fn read(root: &Path, relative: &str) -> Result<Option<Vec<u8>>> {
    let path = safe(root, relative)?;
    #[cfg(unix)]
    if let Ok(meta) = fs::metadata(&path) {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            meta.nlink() == 1,
            "hard-linked managed file is unsupported: {}",
            path.display()
        );
    }
    read_file(&path)
}

pub fn read_file(path: &Path) -> Result<Option<Vec<u8>>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        meta.is_file() && meta.len() <= MAX_FILE,
        "expected bounded regular file: {}",
        path.display()
    );
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_FILE, "file too large");
    Ok(Some(bytes))
}

pub fn mkdir(root: &Path, relative: &str) -> Result<PathBuf> {
    let path = safe(root, relative)?;
    #[cfg(unix)]
    check_directories(root, &path)?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&path)?;
    #[cfg(unix)]
    check_directories(root, &path)?;
    safe(root, relative)
}

#[cfg(unix)]
fn check_directories(root: &Path, path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut directory = root.to_owned();
    let mut dirs = vec![directory.clone()];
    for part in path.strip_prefix(root)?.components() {
        directory.push(part.as_os_str());
        dirs.push(directory.clone());
    }
    for directory in dirs {
        match fs::symlink_metadata(&directory) {
            Ok(meta) => ensure!(
                meta.is_dir()
                    && !meta.file_type().is_symlink()
                    && meta.permissions().mode() & 0o022 == 0,
                "managed directory is unsafe: {}",
                directory.display()
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

pub fn write(root: &Path, relative: &str, data: Option<&[u8]>, mode: Option<u32>) -> Result<()> {
    write_inner(root, relative, data, mode, None)
}

pub fn replace(
    root: &Path,
    relative: &str,
    after: &super::Snapshot,
    before: &super::Snapshot,
) -> Result<()> {
    write_inner(
        root,
        relative,
        after.data.as_deref(),
        after.mode,
        Some(before),
    )
}

fn write_inner(
    root: &Path,
    relative: &str,
    data: Option<&[u8]>,
    mode: Option<u32>,
    expected: Option<&super::Snapshot>,
) -> Result<()> {
    let check = || -> Result<()> {
        if let Some(expected) = expected {
            ensure!(
                &super::snapshot(root, relative)? == expected,
                "file changed before replacement: {relative}"
            );
        }
        Ok(())
    };
    let path = safe(root, relative)?;
    #[cfg(unix)]
    check_directories(root, path.parent().context("missing parent")?)?;
    let Some(data) = data else {
        check()?;
        match fs::remove_file(&path) {
            Ok(()) => {
                sync_parent(&path)?;
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        }
    };
    let parent = path.parent().context("missing parent")?;
    if let Some(rel) = parent
        .strip_prefix(root)?
        .to_str()
        .filter(|s| !s.is_empty())
    {
        mkdir(root, rel)?;
    }
    safe(root, relative)?;
    let temp = parent.join(format!(
        ".skillpilot-tmp-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    stage(&temp, data, mode)?;
    let mut renamed = false;
    let result = (|| -> Result<()> {
        safe(root, relative)?;
        #[cfg(unix)]
        check_directories(root, parent)?;
        check()?;
        fs::rename(&temp, &path)?;
        renamed = true;
        sync_parent(&path)?;
        Ok(())
    })();
    if result.is_err() && !renamed {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn stage(temp: &Path, data: &[u8], mode: Option<u32>) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    // A failed exclusive open does not give us ownership of the path.
    let mut file = options.open(temp)?;
    let result = (|| -> Result<()> {
        file.write_all(data)?;
        #[cfg(unix)]
        if let Some(mode) = mode {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(mode))?;
        }
        #[cfg(not(unix))]
        let _ = mode;
        file.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        drop(file);
        let _ = fs::remove_file(temp);
    }
    result
}

fn sync_parent(path: &Path) -> Result<()> {
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        fs::File::open(parent)?.sync_all()?;
    }
    Ok(())
}

pub fn text(bytes: &[u8]) -> Result<&str> {
    ensure!(bytes.len() <= 1_048_576, "configuration file exceeds 1 MiB");
    std::str::from_utf8(bytes).context("configuration is not UTF-8")
}

pub fn mode(root: &Path, relative: &str) -> Result<Option<u32>> {
    let path = safe(root, relative)?;
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Ok(Some(meta.permissions().mode() & 0o777))
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        Ok(Some(0o600))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staging_collision_preserves_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("existing");
        fs::write(&path, b"existing data").unwrap();
        assert!(stage(&path, b"replacement", Some(0o600)).is_err());
        assert_eq!(fs::read(path).unwrap(), b"existing data");
    }
}

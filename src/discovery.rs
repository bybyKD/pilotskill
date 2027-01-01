use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_FILE_BYTES: u64 = 1_048_576;
const MAX_FRONTMATTER_BYTES: usize = 65_536;
const MAX_DEPTH: usize = 12;

#[derive(Debug, Clone, Serialize)]
pub struct Root {
    pub path: PathBuf,
    pub scope: String,
    pub explicit: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub scope: String,
    pub content_hash: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Discovery {
    pub skills: Vec<Skill>,
    pub warnings: Vec<String>,
}

#[derive(Deserialize)]
struct Metadata {
    name: String,
    description: String,
}

/// Build the same scope key for scan and search, independent of root existence.
pub fn scope_key(
    cwd: &Path,
    defaults: bool,
    extra_roots: &[PathBuf],
    home: Option<&Path>,
) -> Result<String> {
    let cwd = cwd.canonicalize().context("resolve working directory")?;
    let mut roots = extra_roots
        .iter()
        .map(|p| {
            if p.is_absolute() {
                p.clone()
            } else {
                cwd.join(p)
            }
        })
        .map(|p| path_string(&p))
        .collect::<Result<Vec<_>>>()?;
    roots.sort();
    roots.dedup();
    let home = if defaults {
        home.map(path_string).transpose()?
    } else {
        None
    };
    let key = serde_json::to_vec(&(path_string(&cwd)?, defaults, roots, home))?;
    Ok(hash(&key))
}

pub fn roots(
    cwd: &Path,
    defaults: bool,
    extra_roots: &[PathBuf],
    home: Option<&Path>,
) -> Result<Vec<Root>> {
    let cwd = cwd.canonicalize().context("resolve working directory")?;
    ensure!(cwd.is_dir(), "working directory is not a directory");
    let mut result = Vec::new();
    if defaults {
        let git_root = cwd.ancestors().find(|p| p.join(".git").exists());
        for dir in cwd.ancestors() {
            result.push(Root {
                path: dir.join(".agents/skills"),
                scope: "project".into(),
                explicit: false,
            });
            if Some(dir) == git_root || git_root.is_none() {
                break;
            }
        }
        if let Some(home) = home {
            result.push(Root {
                path: home.join(".agents/skills"),
                scope: "user".into(),
                explicit: false,
            });
        }
        #[cfg(unix)]
        result.push(Root {
            path: PathBuf::from("/etc/codex/skills"),
            scope: "admin".into(),
            explicit: false,
        });
    }
    for root in extra_roots {
        result.push(Root {
            path: if root.is_absolute() {
                root.clone()
            } else {
                cwd.join(root)
            },
            scope: "explicit".into(),
            explicit: true,
        });
    }
    Ok(result)
}

pub fn discover(roots: &[Root]) -> Result<Discovery> {
    ensure!(roots.len() <= 128, "too many skill roots");
    let mut result = Discovery::default();
    let mut seen_files = HashSet::new();
    for root in roots {
        let metadata = match fs::symlink_metadata(&root.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !root.explicit => {
                continue;
            }
            Err(error) => {
                return Err(error).with_context(|| format!("inspect root {}", root.path.display()));
            }
        };
        if metadata.file_type().is_symlink() && !root.explicit {
            result.warnings.push(format!(
                "Skipped symlinked default root {}",
                root.path.display()
            ));
            continue;
        }
        let base = root
            .path
            .canonicalize()
            .with_context(|| format!("resolve root {}", root.path.display()))?;
        ensure!(
            base.is_dir(),
            "skill root is not a directory: {}",
            base.display()
        );
        let mut seen_dirs = HashSet::new();
        walk(
            &base,
            &base,
            root,
            0,
            &mut seen_dirs,
            &mut seen_files,
            &mut result,
        )?;
    }
    result.skills.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
fn walk(
    dir: &Path,
    base: &Path,
    root: &Root,
    depth: usize,
    seen_dirs: &mut HashSet<PathBuf>,
    seen_files: &mut HashSet<PathBuf>,
    result: &mut Discovery,
) -> Result<()> {
    if !seen_dirs.insert(dir.to_path_buf()) {
        return Ok(());
    }
    ensure!(
        seen_dirs.len() <= 10_000 && seen_files.len() <= 10_000,
        "skill scan exceeds safety limit"
    );
    if depth > MAX_DEPTH {
        result.warnings.push(format!(
            "Skipped directory beyond depth limit: {}",
            dir.display()
        ));
        return Ok(());
    }
    let skill_file = dir.join("SKILL.md");
    if skill_file.exists() || fs::symlink_metadata(&skill_file).is_ok() {
        let path = skill_file
            .canonicalize()
            .with_context(|| format!("resolve {}", skill_file.display()))?;
        if !path.starts_with(base) {
            result.warnings.push(format!(
                "Skipped skill outside approved root: {}",
                skill_file.display()
            ));
            return Ok(());
        }
        if seen_files.insert(path.clone()) {
            match read_skill(&path, &root.scope) {
                Ok(skill) => result.skills.push(skill),
                Err(err) if err.downcast_ref::<std::io::Error>().is_some() => return Err(err),
                Err(err) => result
                    .warnings
                    .push(format!("Skipped {}: {err:#}", path.display())),
            }
        }
        return Ok(());
    }
    let mut entries = fs::read_dir(dir)
        .with_context(|| format!("read directory {}", dir.display()))?
        .take(10_001)
        .collect::<std::io::Result<Vec<_>>>()?;
    ensure!(
        entries.len() <= 10_000,
        "directory exceeds scan limit: {}",
        dir.display()
    );
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let ty = entry.file_type()?;
        if !ty.is_dir() && !ty.is_symlink() {
            continue;
        }
        let path = match entry.path().canonicalize() {
            Ok(path) => path,
            Err(err) => {
                result
                    .warnings
                    .push(format!("Skipped {}: {err}", entry.path().display()));
                continue;
            }
        };
        if !path.starts_with(base) {
            result.warnings.push(format!(
                "Skipped link outside approved root: {}",
                entry.path().display()
            ));
        } else if path.is_dir() {
            walk(&path, base, root, depth + 1, seen_dirs, seen_files, result)?;
        }
    }
    Ok(())
}

fn read_skill(path: &Path, scope: &str) -> Result<Skill> {
    ensure!(path.is_file(), "not a regular file");
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_FILE_BYTES,
        "skill exceeds size limit"
    );
    let text = std::str::from_utf8(&bytes).context("skill is not UTF-8")?;
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    ensure!(lines.next() == Some("---"), "missing frontmatter");
    let mut front = String::new();
    let mut closed = false;
    for line in lines {
        if line == "---" {
            closed = true;
            break;
        }
        front.push_str(line);
        front.push('\n');
        ensure!(
            front.len() <= MAX_FRONTMATTER_BYTES,
            "frontmatter exceeds size limit"
        );
    }
    ensure!(closed, "unterminated frontmatter");
    // Reject YAML anchors, aliases and tags before parsing untrusted metadata.
    ensure!(
        !front.split_whitespace().any(|word| {
            let w = word.trim_start_matches([':', '[', '{', ',']);
            w.as_bytes()
                .first()
                .is_some_and(|b| matches!(b, b'&' | b'*' | b'!'))
                && w.as_bytes()
                    .get(1)
                    .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
        }),
        "YAML anchors, aliases and tags are unsupported"
    );
    let metadata: Metadata =
        serde_norway::from_str(&front).map_err(|_| anyhow::anyhow!("invalid YAML metadata"))?;
    let name = metadata.name.trim().to_string();
    let description = metadata.description.trim().to_string();
    ensure!(
        !name.is_empty() && name.len() <= 128 && !name.chars().any(char::is_control),
        "invalid skill name"
    );
    ensure!(
        !description.is_empty()
            && description.len() <= 8192
            && !description
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')),
        "invalid skill description"
    );
    Ok(Skill {
        id: hash(path_string(path)?.as_bytes()),
        name,
        description,
        path: path.into(),
        scope: scope.into(),
        content_hash: hash(&bytes),
    })
}

pub fn path_string(path: &Path) -> Result<String> {
    let value = path.to_str().context("non-UTF-8 paths are unsupported")?;
    ensure!(
        !value.chars().any(char::is_control),
        "control characters in paths are unsupported"
    );
    Ok(value.to_owned())
}

pub fn hash(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    Sha256::digest(bytes)
        .iter()
        .flat_map(|b| {
            [
                HEX[(b >> 4) as usize] as char,
                HEX[(b & 15) as usize] as char,
            ]
        })
        .collect()
}

/// Confirm that an indexed file still resolves to the same path and content.
/// This check cannot protect against a filesystem changed concurrently.
pub fn verify_skill(skill: &Skill) -> Result<u64> {
    let canonical = skill.path.canonicalize().context("resolve indexed skill")?;
    ensure!(canonical == skill.path, "indexed path changed");
    let metadata = fs::metadata(&canonical)?;
    ensure!(
        metadata.is_file() && metadata.len() <= MAX_FILE_BYTES,
        "invalid indexed skill file"
    );
    let mut bytes = Vec::new();
    fs::File::open(&canonical)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_FILE_BYTES && hash(&bytes) == skill.content_hash,
        "indexed skill changed; scan again"
    );
    Ok(bytes.len() as u64)
}

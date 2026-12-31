use crate::discovery::{Discovery, Skill, path_string};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const APPLICATION_ID: i64 = 0x53504c54;
const SCHEMA_VERSION: i64 = 3;

#[derive(Debug, Serialize)]
pub struct Duplicate {
    pub name: String,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Serialize)]
pub struct ScanReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub unchanged: usize,
    pub duplicates: Vec<Duplicate>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct SearchHit {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub scope: String,
    /// SQLite's BM25 score. Lower values rank first.
    pub score: f64,
}

#[derive(Debug, Serialize)]
pub struct AuditReport {
    pub indexed: usize,
    pub duplicates: Vec<Duplicate>,
    pub scan_warnings: Vec<String>,
    pub stale_paths: Vec<PathBuf>,
}

pub struct Registry {
    pub(crate) connection: Connection,
}

impl Registry {
    /// Open or initialize a SkillPilot database. Refuse unrelated SQLite files.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            let mut builder = std::fs::DirBuilder::new();
            builder.recursive(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder
                .create(parent)
                .context("create database directory")?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(path) {
            Ok(file) => drop(file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(error) => return Err(error).context("create registry database"),
        }
        ensure!(
            std::fs::symlink_metadata(path)?.file_type().is_file(),
            "database must be a regular file, not a symlink"
        );
        let mut connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .context("open registry database")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let app_id: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if app_id == 0 && version == 0 {
            let tables: i64 = tx.query_row(
                "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )?;
            ensure!(tables == 0, "refusing to initialize an unrelated database");
            tx.execute_batch(&format!(
                "CREATE TABLE scans (scope_key TEXT PRIMARY KEY, scanned_at TEXT NOT NULL);
                 CREATE TABLE skills (
                   scope_key TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL,
                   description TEXT NOT NULL, path TEXT NOT NULL, scope TEXT NOT NULL,
                   content_hash TEXT NOT NULL, PRIMARY KEY (scope_key, id)
                 );
                 CREATE TABLE scan_warnings (scope_key TEXT NOT NULL, position INTEGER NOT NULL, message TEXT NOT NULL, PRIMARY KEY(scope_key, position));
                 CREATE VIRTUAL TABLE skill_search USING fts5(
                   scope_key UNINDEXED, id UNINDEXED, name, description, tokenize='unicode61'
                 );
                 PRAGMA application_id = {APPLICATION_ID};
                 PRAGMA user_version = {SCHEMA_VERSION};"
            ))?;
        } else if app_id == APPLICATION_ID && (version == 1 || version == 2) {
            if version == 1 {
                tx.execute_batch("CREATE TABLE scan_warnings (scope_key TEXT NOT NULL, position INTEGER NOT NULL, message TEXT NOT NULL, PRIMARY KEY(scope_key, position));")?;
            }
        } else {
            validate_version(app_id, version)?;
        }
        if version < 3 {
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS runs (
                   id TEXT PRIMARY KEY, scope_key TEXT NOT NULL, correlation TEXT, created_at TEXT NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS runs_correlation ON runs(scope_key, correlation, created_at);
                 CREATE TABLE IF NOT EXISTS run_skills (
                   run_id TEXT NOT NULL, skill_id TEXT NOT NULL, PRIMARY KEY(run_id, skill_id)
                 );
                 CREATE TABLE IF NOT EXISTS evidence (
                   run_id TEXT NOT NULL, skill_id TEXT NOT NULL, kind TEXT NOT NULL,
                   PRIMARY KEY(run_id, skill_id, kind)
                 );
                 CREATE TABLE IF NOT EXISTS feedback (
                   run_id TEXT PRIMARY KEY, rating TEXT NOT NULL, created_at TEXT NOT NULL
                 );
                 PRAGMA user_version = 3;"
            )?;
        }
        tx.commit()?;
        Ok(Self { connection })
    }

    /// Open an existing registry without creating or modifying it.
    pub fn read_only(path: &Path) -> Result<Self> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .context("open registry read-only; run `skillpilot scan` first")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        let app_id = connection.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let version = connection.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        validate_version(app_id, version)?;
        Ok(Self { connection })
    }

    /// Replace only this scope's snapshot, atomically updating the FTS index.
    pub fn update(&mut self, scope_key: &str, discovery: Discovery) -> Result<ScanReport> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut old: HashMap<String, (String, String)> = {
            let mut stmt =
                tx.prepare("SELECT id, content_hash, scope FROM skills WHERE scope_key = ?1")?;
            let rows = stmt.query_map([scope_key], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        tx.execute(
            "DELETE FROM scan_warnings WHERE scope_key = ?1",
            [scope_key],
        )?;
        for (position, warning) in discovery.warnings.iter().enumerate() {
            tx.execute(
                "INSERT INTO scan_warnings (scope_key, position, message) VALUES (?1, ?2, ?3)",
                params![scope_key, position as i64, warning],
            )?;
        }
        let mut report = ScanReport {
            added: 0,
            updated: 0,
            removed: 0,
            unchanged: 0,
            duplicates: Vec::new(),
            warnings: discovery.warnings,
        };
        for skill in &discovery.skills {
            let previous = old.remove(&skill.id);
            if previous
                .as_ref()
                .is_some_and(|(hash, scope)| hash == &skill.content_hash && scope == &skill.scope)
            {
                report.unchanged += 1;
                continue;
            }
            if previous.is_some() {
                report.updated += 1;
            } else {
                report.added += 1;
            }
            write_skill(&tx, scope_key, skill)?;
        }
        report.removed = old.len();
        for id in old.keys() {
            tx.execute(
                "DELETE FROM skills WHERE scope_key = ?1 AND id = ?2",
                params![scope_key, id],
            )?;
            tx.execute(
                "DELETE FROM skill_search WHERE scope_key = ?1 AND id = ?2",
                params![scope_key, id],
            )?;
        }
        tx.execute("INSERT OR REPLACE INTO scans (scope_key, scanned_at) VALUES (?1, strftime('%Y-%m-%dT%H:%M:%fZ','now'))", [scope_key])?;
        report.duplicates = duplicates(&tx, scope_key)?;
        tx.commit()?;
        Ok(report)
    }

    pub fn list(&self, scope_key: &str) -> Result<Vec<Skill>> {
        self.ensure_scanned(scope_key)?;
        let mut stmt = self.connection.prepare(
            "SELECT id, name, description, path, scope, content_hash FROM skills WHERE scope_key = ?1 ORDER BY name COLLATE NOCASE, path"
        )?;
        let rows = stmt.query_map([scope_key], |r| {
            Ok(Skill {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                path: PathBuf::from(r.get::<_, String>(3)?),
                scope: r.get(4)?,
                content_hash: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn audit(&self, scope_key: &str) -> Result<AuditReport> {
        let skills = self.list(scope_key)?;
        let mut stmt = self
            .connection
            .prepare("SELECT message FROM scan_warnings WHERE scope_key = ?1 ORDER BY position")?;
        let warnings = stmt
            .query_map([scope_key], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        let mut names: HashMap<String, Vec<PathBuf>> = HashMap::new();
        let mut stale_paths = Vec::new();
        for skill in &skills {
            names
                .entry(skill.name.to_ascii_lowercase())
                .or_default()
                .push(skill.path.clone());
            if crate::discovery::verify_skill(skill).is_err() {
                stale_paths.push(skill.path.clone());
            }
        }
        let mut duplicates: Vec<_> = names
            .into_iter()
            .filter(|(_, paths)| paths.len() > 1)
            .map(|(name, paths)| Duplicate { name, paths })
            .collect();
        duplicates.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(AuditReport {
            indexed: skills.len(),
            duplicates,
            scan_warnings: warnings,
            stale_paths,
        })
    }

    fn ensure_scanned(&self, scope_key: &str) -> Result<()> {
        let scanned: bool = self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM scans WHERE scope_key = ?1)",
            [scope_key],
            |r| r.get(0),
        )?;
        ensure!(
            scanned,
            "this working scope has not been scanned; run `skillpilot scan` with the same options"
        );
        Ok(())
    }

    pub fn search(&self, scope_key: &str, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        ensure!(
            (1..=100).contains(&limit),
            "limit must be between 1 and 100"
        );
        self.ensure_scanned(scope_key)?;
        let expression = fts_query(query)?;
        let mut stmt = self.connection.prepare(
            "SELECT s.id, s.name, s.description, s.path, s.scope, bm25(skill_search, 0.0, 0.0, 5.0, 1.0)
             FROM skill_search JOIN skills s ON s.scope_key = skill_search.scope_key AND s.id = skill_search.id
             WHERE skill_search MATCH ?1 AND skill_search.scope_key = ?2
             ORDER BY 6, s.name COLLATE NOCASE, s.path LIMIT ?3"
        )?;
        let rows = stmt.query_map(params![expression, scope_key, limit as i64], |r| {
            Ok(SearchHit {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                path: PathBuf::from(r.get::<_, String>(3)?),
                scope: r.get(4)?,
                score: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn quick_check(&self) -> Result<String> {
        Ok(self
            .connection
            .query_row("PRAGMA quick_check", [], |r| r.get(0))?)
    }
}

fn validate_version(app_id: i64, version: i64) -> Result<()> {
    ensure!(app_id == APPLICATION_ID, "not a SkillPilot database");
    ensure!(
        version == SCHEMA_VERSION,
        "unsupported registry schema {version}; expected {SCHEMA_VERSION}"
    );
    Ok(())
}

fn write_skill(tx: &rusqlite::Transaction<'_>, scope_key: &str, skill: &Skill) -> Result<()> {
    let path = path_string(&skill.path)?;
    tx.execute(
        "INSERT OR REPLACE INTO skills (scope_key,id,name,description,path,scope,content_hash) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![scope_key, skill.id, skill.name, skill.description, path, skill.scope, skill.content_hash],
    )?;
    tx.execute(
        "DELETE FROM skill_search WHERE scope_key = ?1 AND id = ?2",
        params![scope_key, skill.id],
    )?;
    tx.execute(
        "INSERT INTO skill_search (scope_key,id,name,description) VALUES (?1,?2,?3,?4)",
        params![scope_key, skill.id, skill.name, skill.description],
    )?;
    Ok(())
}

fn duplicates(tx: &rusqlite::Transaction<'_>, scope_key: &str) -> Result<Vec<Duplicate>> {
    let mut stmt = tx.prepare(
        "SELECT name, path FROM skills WHERE scope_key = ?1 AND name COLLATE NOCASE IN
         (SELECT name FROM skills WHERE scope_key = ?1 GROUP BY name COLLATE NOCASE HAVING count(*) > 1)
         ORDER BY name COLLATE NOCASE, path"
    )?;
    let rows = stmt.query_map([scope_key], |r| {
        Ok((
            r.get::<_, String>(0)?,
            PathBuf::from(r.get::<_, String>(1)?),
        ))
    })?;
    let mut result: Vec<Duplicate> = Vec::new();
    for row in rows {
        let (name, path) = row?;
        if let Some(last) = result
            .last_mut()
            .filter(|d| d.name.eq_ignore_ascii_case(&name))
        {
            last.paths.push(path);
        } else {
            result.push(Duplicate {
                name,
                paths: vec![path],
            });
        }
    }
    Ok(result)
}

fn fts_query(query: &str) -> Result<String> {
    ensure!(query.len() <= 4096, "search query exceeds 4096 bytes");
    let words: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .take(32)
        .collect();
    if words.is_empty() {
        bail!("search query must contain a letter or number");
    }
    Ok(words
        .iter()
        .map(|word| format!("\"{word}\""))
        .collect::<Vec<_>>()
        .join(" OR "))
}

/// Verify FTS5 in the SQLite library used by this binary.
pub fn check_fts5() -> Result<()> {
    let connection = Connection::open_in_memory()?;
    connection.execute_batch(
        "CREATE VIRTUAL TABLE probe USING fts5(content); INSERT INTO probe VALUES ('skillpilot');",
    )?;
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM probe WHERE probe MATCH 'skillpilot'",
        [],
        |r| r.get(0),
    )?;
    ensure!(count == 1, "FTS5 search probe failed");
    Ok(())
}

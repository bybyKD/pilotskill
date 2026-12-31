use skillpilot::discovery::{Root, discover, roots, scope_key};
use skillpilot::registry::{Registry, check_fts5};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn skill(root: &Path, folder: &str, name: &str, description: &str) -> PathBuf {
    let dir = root.join(folder);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("SKILL.md");
    fs::write(
        &file,
        format!("---\nname: {name}\ndescription: {description}\n---\n# Instructions\n"),
    )
    .unwrap();
    file
}

fn root(path: &Path) -> Root {
    Root {
        path: path.into(),
        scope: "explicit".into(),
        explicit: true,
    }
}

#[test]
fn bundled_sqlite_has_fts5() {
    check_fts5().unwrap();
}

#[test]
fn discovers_searches_and_tracks_changes() {
    let temp = TempDir::new().unwrap();
    let dir = temp.path().join("skills");
    let first = skill(&dir, "one", "debugging", "Investigate difficult bugs");
    let second = skill(&dir, "two", "copywriting", "Write landing page copy");
    let mut db = Registry::open(&temp.path().join("registry.sqlite3")).unwrap();
    let scan = || discover(&[root(&dir)]).unwrap();
    let initial = db.update("scope-a", scan()).unwrap();
    assert_eq!((initial.added, initial.updated, initial.removed), (2, 0, 0));
    assert_eq!(
        db.search("scope-a", "difficult bugs", 10).unwrap()[0].name,
        "debugging"
    );
    assert_eq!(db.update("scope-a", scan()).unwrap().unchanged, 2);
    fs::write(
        &first,
        "---\nname: debugging\ndescription: Diagnose regressions\n---\nUpdated\n",
    )
    .unwrap();
    fs::remove_file(second).unwrap();
    let changed = db.update("scope-a", scan()).unwrap();
    assert_eq!((changed.updated, changed.removed), (1, 1));
    assert!(db.search("scope-a", "landing", 10).unwrap().is_empty());
    assert_eq!(db.search("scope-a", "regressions", 10).unwrap().len(), 1);
}

#[test]
fn scopes_do_not_remove_each_others_records() {
    let temp = TempDir::new().unwrap();
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    skill(&a, "one", "alpha", "Alpha task");
    skill(&b, "two", "beta", "Beta task");
    let mut db = Registry::open(&temp.path().join("db")).unwrap();
    db.update("a", discover(&[root(&a)]).unwrap()).unwrap();
    db.update("b", discover(&[root(&b)]).unwrap()).unwrap();
    fs::remove_dir_all(a.join("one")).unwrap();
    db.update("a", discover(&[root(&a)]).unwrap()).unwrap();
    assert_eq!(db.search("b", "beta", 5).unwrap().len(), 1);
    assert!(db.search("a", "alpha", 5).unwrap().is_empty());
    assert!(db.search("missing", "beta", 5).is_err());
}

#[test]
fn duplicate_names_are_reported_without_merging_paths() {
    let temp = TempDir::new().unwrap();
    skill(temp.path(), "one", "review", "Review code");
    skill(temp.path(), "two", "REVIEW", "Review documents");
    let mut db = Registry::open(&temp.path().join("db")).unwrap();
    let report = db
        .update("scope", discover(&[root(temp.path())]).unwrap())
        .unwrap();
    assert_eq!(report.duplicates.len(), 1);
    assert_eq!(report.duplicates[0].paths.len(), 2);
    assert_eq!(db.search("scope", "review", 10).unwrap().len(), 2);
}

#[test]
fn malformed_and_oversized_metadata_are_skipped() {
    let temp = TempDir::new().unwrap();
    skill(temp.path(), "valid", "valid", "A useful skill");
    for (folder, content) in [
        ("missing", "No frontmatter".to_string()),
        ("broken", "---\nname: [\n---\n".to_string()),
        (
            "alias",
            "---\nname: &a test\ndescription: *a\n---\n".to_string(),
        ),
        ("oversized", "x".repeat(1_048_577)),
        (
            "longfront",
            format!(
                "---\nname: test\ndescription: {}\n---\n",
                "a".repeat(65_537)
            ),
        ),
    ] {
        let dir = temp.path().join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), content).unwrap();
    }
    let result = discover(&[root(temp.path())]).unwrap();
    assert_eq!(result.skills.len(), 1);
    assert_eq!(result.warnings.len(), 5);
}

#[test]
fn multiline_yaml_and_crlf_are_supported() {
    let temp = TempDir::new().unwrap();
    let dir = temp.path().join("example");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("SKILL.md"), "---\r\nname: example\r\ndescription: >\r\n  First line\r\n  second line\r\n---\r\nBody\r\n").unwrap();
    let result = discover(&[root(temp.path())]).unwrap();
    assert!(result.warnings.is_empty());
    assert!(
        result.skills[0]
            .description
            .contains("First line second line")
    );
}

#[cfg(unix)]
#[test]
fn links_cannot_escape_or_loop() {
    use std::os::unix::fs::symlink;
    let temp = TempDir::new().unwrap();
    let allowed = temp.path().join("allowed");
    let outside = temp.path().join("outside");
    skill(&allowed, "good", "good", "Allowed skill");
    skill(&outside, "secret", "secret", "Outside skill");
    symlink(&outside, allowed.join("escape")).unwrap();
    symlink(&allowed, allowed.join("loop")).unwrap();
    let result = discover(&[root(&allowed)]).unwrap();
    assert_eq!(result.skills.len(), 1);
    assert_eq!(result.skills[0].name, "good");
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.contains("outside approved root"))
    );
}

#[test]
fn explicit_missing_root_fails_before_database_update() {
    let temp = TempDir::new().unwrap();
    assert!(discover(&[root(&temp.path().join("missing"))]).is_err());
}

#[test]
fn project_roots_stop_at_git_root_and_scope_is_stable() {
    let temp = TempDir::new().unwrap();
    let project = temp.path().join("project");
    let nested = project.join("nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(project.join(".git"), "gitdir: elsewhere").unwrap();
    let found = roots(&nested, true, &[], None).unwrap();
    assert_eq!(found.iter().filter(|r| r.scope == "project").count(), 2);
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let one = scope_key(&nested, false, &[a.clone(), b.clone()], None).unwrap();
    let two = scope_key(&nested, false, &[b, a], None).unwrap();
    assert_eq!(one, two);
    assert_ne!(one, scope_key(&project, false, &[], None).unwrap());
}

#[test]
fn search_input_is_data_and_limits_are_checked() {
    let temp = TempDir::new().unwrap();
    let dir = temp.path().join("skills");
    skill(&dir, "one", "review", "Review code safely");
    let mut db = Registry::open(&temp.path().join("db")).unwrap();
    db.update("scope", discover(&[root(&dir)]).unwrap())
        .unwrap();
    assert_eq!(db.search("scope", "\"review\" OR *", 10).unwrap().len(), 1);
    assert!(db.search("scope", "***", 10).is_err());
    assert!(db.search("scope", "review", 0).is_err());
    assert!(db.search("scope", &"x".repeat(4097), 10).is_err());
}

#[test]
fn refuses_unrelated_database_without_changing_it() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("other.sqlite3");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE important (value TEXT); INSERT INTO important VALUES ('keep');")
        .unwrap();
    drop(db);
    assert!(Registry::open(&path).is_err());
    let db = rusqlite::Connection::open(&path).unwrap();
    let value: String = db
        .query_row("SELECT value FROM important", [], |r| r.get(0))
        .unwrap();
    assert_eq!(value, "keep");
}

#[test]
fn upgrades_version_one_without_losing_index() {
    let temp = TempDir::new().unwrap();
    let dir = temp.path().join("skills");
    skill(&dir, "one", "review", "Review code");
    let path = temp.path().join("registry");
    {
        let mut db = Registry::open(&path).unwrap();
        db.update("scope", discover(&[root(&dir)]).unwrap())
            .unwrap();
    }
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("DROP TABLE scan_warnings; PRAGMA user_version = 1;")
            .unwrap();
    }
    let db = Registry::open(&path).unwrap();
    assert_eq!(db.list("scope").unwrap().len(), 1);
    assert_eq!(db.search("scope", "review", 10).unwrap().len(), 1);
    assert!(db.audit("scope").unwrap().scan_warnings.is_empty());
}

#[test]
fn upgrades_version_two_with_empty_evidence_tables() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("registry");
    drop(Registry::open(&path).unwrap());
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("DROP TABLE evidence; DROP TABLE feedback; DROP TABLE run_skills; DROP TABLE runs; PRAGMA user_version=2;").unwrap();
    }
    let db = Registry::open(&path).unwrap();
    assert_eq!(db.stats("scope").unwrap().runs, 0);
}

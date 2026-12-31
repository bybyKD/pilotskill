use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::process::{Command, Output};
use tempfile::TempDir;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pilotskill"))
        .args(args)
        .output()
        .unwrap()
}

fn success_json(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn catalog_and_install_preview_are_offline_and_approval_bound() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("skills");
    let root = root.to_str().unwrap();
    let catalog = success_json(run(&["--json", "skills", "packs"]));
    let skills = catalog.as_array().unwrap();
    let names: BTreeSet<_> = skills.iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), 26);
    assert_eq!(skills.len(), names.len());
    for skill in skills {
        assert!(
            skill["source"]
                .as_str()
                .unwrap()
                .starts_with("https://github.com/")
        );
        assert!(matches!(
            skill["license"].as_str(),
            Some("MIT" | "Apache-2.0")
        ));
    }
    let preview = success_json(run(&[
        "skills",
        "install",
        "essential",
        "--skills-dir",
        root,
    ]));
    assert!(!std::path::Path::new(root).exists());
    assert_eq!(preview["entries"].as_array().unwrap().len(), 3);
    assert!(
        !run(&[
            "skills",
            "install",
            "essential",
            "--skills-dir",
            root,
            "--approve",
            "wrong"
        ])
        .status
        .success()
    );
    assert!(!std::path::Path::new(root).exists());
    let approval = preview["approval"].as_str().unwrap();
    assert!(
        run(&[
            "skills",
            "install",
            "essential",
            "--skills-dir",
            root,
            "--approve",
            approval
        ])
        .status
        .success()
    );
    let again = success_json(run(&[
        "skills",
        "install",
        "essential",
        "--skills-dir",
        root,
        "--yes",
    ]));
    assert!(again["approval"].is_null());
    assert!(std::path::Path::new(root).join("tdd/SKILL.md").is_file());
}

#[test]
fn collisions_and_modified_skills_are_preserved() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("skills");
    fs::create_dir_all(root.join("tdd")).unwrap();
    fs::write(root.join("tdd/SKILL.md"), "my own skill").unwrap();
    let root_str = root.to_str().unwrap();
    let plan = success_json(run(&[
        "skills",
        "install",
        "essential",
        "--skills-dir",
        root_str,
        "--yes",
    ]));
    assert!(
        plan["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["name"] == "tdd" && e["status"] == "skipped: existing or modified files")
    );
    fs::write(root.join("code-review/notes.txt"), "keep me").unwrap();
    success_json(run(&[
        "skills",
        "uninstall",
        "essential",
        "--skills-dir",
        root_str,
        "--yes",
    ]));
    assert_eq!(
        fs::read_to_string(root.join("tdd/SKILL.md")).unwrap(),
        "my own skill"
    );
    assert_eq!(
        fs::read_to_string(root.join("code-review/notes.txt")).unwrap(),
        "keep me"
    );
    assert!(!root.join("diagnosing-bugs").exists());
}

#[test]
fn all_bundles_include_provenance_and_are_discoverable() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("skills");
    success_json(run(&[
        "skills",
        "install",
        "all",
        "--skills-dir",
        root.to_str().unwrap(),
        "--yes",
    ]));
    let catalog = success_json(run(&["--json", "skills", "packs"]));
    for skill in catalog.as_array().unwrap() {
        let dir = root.join(skill["name"].as_str().unwrap());
        assert!(dir.join("SKILL.md").is_file());
        assert!(dir.join("LICENSE.upstream").is_file() || dir.join("LICENSE.txt").is_file());
        assert!(dir.join("PILOTSKILL-SOURCE.json").is_file());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_ne!(
            fs::metadata(root.join("playwright/scripts/playwright_cli.sh"))
                .unwrap()
                .permissions()
                .mode()
                & 0o111,
            0
        );
    }
    let db = temp.path().join("registry.sqlite3");
    let scan = success_json(run(&[
        "--db",
        db.to_str().unwrap(),
        "--no-default-roots",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "scan",
    ]));
    assert_eq!(scan["added"], 26);
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    use std::os::unix::fs::symlink;
    let temp = TempDir::new().unwrap();
    let outside = temp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    let link = temp.path().join("link");
    symlink(&outside, &link).unwrap();
    assert!(
        !run(&[
            "skills",
            "install",
            "essential",
            "--skills-dir",
            link.to_str().unwrap(),
            "--yes"
        ])
        .status
        .success()
    );
    let root = temp.path().join("skills");
    fs::create_dir(&root).unwrap();
    symlink(&outside, root.join("tdd")).unwrap();
    success_json(run(&[
        "skills",
        "install",
        "tdd",
        "--skills-dir",
        root.to_str().unwrap(),
        "--yes",
    ]));
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}

#[test]
fn presets_are_valid_and_install_only_their_skills() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("project-skills");
    let catalog = success_json(run(&["--json", "skills", "packs"]));
    let presets = success_json(run(&["--json", "skills", "presets"]));
    let mut names = BTreeSet::new();
    for preset in presets.as_array().unwrap() {
        assert!(names.insert(preset["name"].as_str().unwrap()));
        let skills = preset["skills"].as_array().unwrap();
        assert!(!skills.is_empty());
        for skill in skills {
            assert!(
                catalog
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["name"] == *skill)
            );
        }
    }
    let plan = success_json(run(&[
        "skills",
        "install",
        "web-dev",
        "--skills-dir",
        root.to_str().unwrap(),
        "--yes",
    ]));
    assert_eq!(plan["entries"].as_array().unwrap().len(), 6);
    assert!(root.join("playwright/SKILL.md").is_file());
    assert!(!root.join("pdf").exists());
    success_json(run(&[
        "skills",
        "uninstall",
        "web-dev",
        "--skills-dir",
        root.to_str().unwrap(),
        "--yes",
    ]));
    assert!(!root.join("playwright").exists());
}

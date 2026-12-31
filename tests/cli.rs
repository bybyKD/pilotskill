use std::fs;
use std::process::Command;
use tempfile::TempDir;

#[test]
fn cli_scan_search_and_doctor_are_offline() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("skills");
    let folder = root.join("example");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("SKILL.md"),
        "---\nname: example\ndescription: Diagnose bugs\n---\nInstructions\n",
    )
    .unwrap();
    let db = temp.path().join("registry.sqlite3");
    let command = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_skillpilot"));
        cmd.arg("--db")
            .arg(&db)
            .arg("--cwd")
            .arg(temp.path())
            .arg("--no-default-roots")
            .arg("--root")
            .arg(&root)
            .arg("--json");
        cmd
    };
    let doctor = command().arg("doctor").output().unwrap();
    assert!(doctor.status.success());
    assert!(!db.exists(), "doctor must not create the database");
    let scan = command().arg("scan").output().unwrap();
    assert!(
        scan.status.success(),
        "{}",
        String::from_utf8_lossy(&scan.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&scan.stdout).unwrap();
    assert_eq!(report["added"], 1);
    let search = command().args(["search", "bugs"]).output().unwrap();
    assert!(search.status.success());
    let hits: serde_json::Value = serde_json::from_slice(&search.stdout).unwrap();
    assert_eq!(hits[0]["name"], "example");
    assert!(
        command()
            .args(["search", "unmatched"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn cli_lists_audits_and_routes_without_writing_configuration() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("skills");
    fs::create_dir_all(root.join("tdd")).unwrap();
    fs::write(
        root.join("tdd/SKILL.md"),
        "---\nname: tdd\ndescription: Test driven development\n---\nInstructions\n",
    )
    .unwrap();
    let db = temp.path().join("db");
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_skillpilot"))
            .arg("--db")
            .arg(&db)
            .arg("--cwd")
            .arg(temp.path())
            .arg("--no-default-roots")
            .arg("--root")
            .arg(&root)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    run(&["scan"]);
    assert_eq!(run(&["skills", "list"])[0]["name"], "tdd");
    assert_eq!(run(&["skills", "audit"])["indexed"], 1);
    assert_eq!(
        run(&["route", "Use tdd"])["recommendations"][0]["name"],
        "tdd"
    );
}

#[test]
fn demo_and_preview_work_without_a_registry() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("skills");
    fs::create_dir_all(root.join("tdd")).unwrap();
    fs::write(
        root.join("tdd/SKILL.md"),
        "---\nname: tdd\ndescription: Test driven development\n---\nInstructions\n",
    )
    .unwrap();
    let db = temp.path().join("missing.db");
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_skillpilot"))
            .arg("--db")
            .arg(&db)
            .arg("--cwd")
            .arg(temp.path())
            .arg("--no-default-roots")
            .arg("--root")
            .arg(&root)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    assert!(
        !run(&["demo"])["recommendations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        run(&["preview", "Use tdd"])["recommendations"][0]["name"],
        "tdd"
    );
    assert!(
        run(&["preview", "What is 2 + 2?"])["recommendations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(!db.exists(), "demo and preview must not create a registry");
}

#[test]
fn preview_accepts_a_task_on_stdin() {
    use std::io::Write;
    use std::process::Stdio;
    let temp = TempDir::new().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_skillpilot"))
        .arg("--cwd")
        .arg(temp.path())
        .arg("--no-default-roots")
        .arg("--json")
        .arg("preview")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"What is 2 + 2?\n")
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["recommendations"], serde_json::json!([]));
}

#[test]
fn public_command_runs_the_demo() {
    let output = Command::new(env!("CARGO_BIN_EXE_pilotskill"))
        .arg("demo")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Sample catalog"));
    let help = Command::new(env!("CARGO_BIN_EXE_pilotskill"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("pilotskill"));
}

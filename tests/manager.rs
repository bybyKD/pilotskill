use serde_json::Value;
use std::{
    fs,
    process::{Command, Output},
};
use tempfile::TempDir;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pilotskill"))
        .args(args)
        .output()
        .unwrap()
}
fn json(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn project_detection_and_recommendations_are_read_only() {
    let tmp = TempDir::new().unwrap();
    fs::write(
        tmp.path().join("package.json"),
        r#"{"dependencies":{"react":"1"},"devDependencies":{"typescript":"1"}}"#,
    )
    .unwrap();
    fs::write(tmp.path().join("Cargo.toml"), "[package]\n").unwrap();
    let cwd = tmp.path().to_str().unwrap();
    let detected = json(run(&[
        "--cwd",
        cwd,
        "--no-default-roots",
        "skills",
        "detect",
    ]));
    assert!(
        detected["technologies"]
            .as_array()
            .unwrap()
            .contains(&Value::from("React"))
    );
    assert!(
        detected["suggested_presets"]
            .as_array()
            .unwrap()
            .contains(&Value::from("rust-dev"))
    );
    let rec = json(run(&[
        "--cwd",
        cwd,
        "--no-default-roots",
        "skills",
        "recommend",
        "Diagnose the bug and write regression tests",
    ]));
    let names: Vec<_> = rec["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"diagnosing-bugs") && names.contains(&"tdd"));
    assert!(!tmp.path().join(".agents").exists());
    assert!(
        !run(&[
            "--cwd",
            cwd,
            "--no-default-roots",
            "skills",
            "recommend",
            "What is React?"
        ])
        .stdout
        .is_empty()
    );
}

#[test]
fn conflicts_and_labeled_evaluation_report_real_results() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("skills");
    for dir in ["one", "two"] {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(
            root.join(dir).join("SKILL.md"),
            "---\nname: duplicate\ndescription: Diagnose bugs\n---\nTest\n",
        )
        .unwrap();
    }
    let root = root.to_str().unwrap();
    let cwd = tmp.path().to_str().unwrap();
    let report = json(run(&[
        "--cwd",
        cwd,
        "--no-default-roots",
        "--root",
        root,
        "skills",
        "doctor",
    ]));
    assert_eq!(report["conflicts"][0]["kind"], "duplicate");
    let cases = tmp.path().join("cases.json");
    fs::write(&cases, r#"[{"id":"bug","prompt":"Diagnose the bug","expected":["diagnosing-bugs"],"prohibited":["pdf"]}]"#).unwrap();
    let report = json(run(&[
        "--cwd",
        cwd,
        "--no-default-roots",
        "skills",
        "evaluate",
        "--cases",
        cases.to_str().unwrap(),
    ]));
    assert_eq!(report["exact"], 1);
    assert_eq!(report["prohibited_hits"], 0);
}

#[test]
fn profiles_pin_content_and_preserve_existing_files() {
    let tmp = TempDir::new().unwrap();
    let profile = tmp.path().join("profile.json");
    let root = tmp.path().join("skills");
    assert!(
        run(&[
            "profile",
            "export",
            "rust-dev",
            "--output",
            profile.to_str().unwrap()
        ])
        .status
        .success()
    );
    assert!(
        !run(&[
            "profile",
            "export",
            "rust-dev",
            "--output",
            profile.to_str().unwrap()
        ])
        .status
        .success()
    );
    let preview = json(run(&[
        "profile",
        "apply",
        profile.to_str().unwrap(),
        "--skills-dir",
        root.to_str().unwrap(),
    ]));
    assert!(!root.exists());
    let approval = preview["approval"].as_str().unwrap();
    json(run(&[
        "profile",
        "apply",
        profile.to_str().unwrap(),
        "--skills-dir",
        root.to_str().unwrap(),
        "--approve",
        approval,
    ]));
    assert!(root.join("tdd/SKILL.md").is_file());
    let mut altered: Value = serde_json::from_slice(&fs::read(&profile).unwrap()).unwrap();
    altered["skills"][0]["fingerprint"] = Value::from("wrong");
    fs::write(&profile, serde_json::to_vec(&altered).unwrap()).unwrap();
    assert!(
        !run(&[
            "profile",
            "apply",
            profile.to_str().unwrap(),
            "--skills-dir",
            root.to_str().unwrap(),
            "--yes"
        ])
        .status
        .success()
    );
}

#[test]
fn agent_targets_and_trusted_source_validation() {
    let tmp = TempDir::new().unwrap();
    let cwd = tmp.path().to_str().unwrap();
    json(run(&[
        "--cwd",
        cwd,
        "skills",
        "install",
        "tdd",
        "--project",
        "--agent",
        "claude",
        "--yes",
    ]));
    assert!(tmp.path().join(".claude/skills/tdd/SKILL.md").is_file());
    let state = tmp.path().join("state");
    let state = state.to_str().unwrap();
    assert!(
        !run(&[
            "sources",
            "add",
            "bad",
            "evil/repo",
            "--path",
            "../escape",
            "--state-dir",
            state,
            "--yes"
        ])
        .status
        .success()
    );
    json(run(&[
        "sources",
        "add",
        "pdf",
        "openai/skills",
        "--path",
        "skills/.curated/pdf",
        "--state-dir",
        state,
        "--yes",
    ]));
    let list = json(run(&["sources", "list", "--state-dir", state]));
    assert_eq!(list["sources"][0]["alias"], "pdf");
    assert!(
        !run(&[
            "sources",
            "add",
            "pdf",
            "openai/skills",
            "--path",
            "skills/.curated/pdf",
            "--state-dir",
            state,
            "--yes"
        ])
        .status
        .success()
    );
}

#[test]
fn dashboard_and_marketplace_use_explicit_inputs() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("measurements.json");
    let output = tmp.path().join("report.html");
    fs::write(&input, r#"[{"configuration":"<script>","task":"test","input_tokens":100,"cached_input_tokens":40,"output_tokens":20,"checks_passed":1,"checks_total":2}]"#).unwrap();
    json(run(&[
        "dashboard",
        "--measurements",
        input.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
    ]));
    let html = fs::read_to_string(&output).unwrap();
    assert!(html.contains("&lt;script&gt;") && !html.contains("<script>"));
    assert!(
        !run(&["dashboard", "--output", output.to_str().unwrap()])
            .status
            .success()
    );
    let list = json(run(&["marketplace", "list", "tdd"]));
    assert_eq!(list["bundled"][0]["name"], "tdd");
    let submit = json(run(&[
        "marketplace",
        "submit",
        "owner/repo",
        "--path",
        "skills/example",
        "--reference",
        "0123456789012345678901234567890123456789",
    ]));
    assert!(
        submit["submission_url"]
            .as_str()
            .unwrap()
            .contains("issues/new")
    );
    assert!(
        !run(&[
            "marketplace",
            "submit",
            "owner/repo",
            "--path",
            "skills/example",
            "--reference",
            "main"
        ])
        .status
        .success()
    );
}

use skillpilot::discovery::{Root, discover};
use skillpilot::registry::Registry;
use skillpilot::routing::{Relations, route};
use std::fs;
use tempfile::TempDir;

fn catalog(names: &[&str]) -> (TempDir, Vec<skillpilot::discovery::Skill>) {
    let dir = TempDir::new().unwrap();
    for name in names {
        let path = dir.path().join(name);
        fs::create_dir(&path).unwrap();
        fs::write(
            path.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: Workflow for {name}\n---\nInstructions\n"),
        )
        .unwrap();
    }
    let skills = discover(&[Root {
        path: dir.path().into(),
        scope: "explicit".into(),
        explicit: true,
    }])
    .unwrap()
    .skills;
    (dir, skills)
}

#[test]
fn routes_distinct_tasks_and_avoids_trivial_or_negated_requests() {
    let (_dir, skills) = catalog(&[
        "diagnosing-bugs",
        "tdd",
        "copywriting",
        "code-review",
        "ponytail-review",
    ]);
    let relations = Relations::default();
    let names = |prompt| {
        route(prompt, &skills, &relations, 8000, 3)
            .unwrap()
            .recommendations
            .into_iter()
            .map(|r| r.name)
            .collect::<Vec<_>>()
    };
    assert!(names("What is 2 + 2?").is_empty());
    assert!(names("Rename this button").is_empty());
    assert!(names("Do not use tdd").is_empty());
    let selected = names("Diagnose the bug and write regression tests");
    assert!(selected.contains(&"diagnosing-bugs".into()));
    assert!(selected.contains(&"tdd".into()));
    assert_eq!(names("Review this code").len(), 1);
    assert!(
        names("Review access.py for correctness and explain the boundary issue")
            .iter()
            .any(|name| name == "code-review" || name == "ponytail-review")
    );
    assert_eq!(names("Review this code"), names("Review this code"));
    assert_eq!(names("Use copywriting and use tdd").len(), 2);
}

#[test]
fn reviewed_dependencies_conflicts_and_scopes_are_enforced() {
    let (_dir, skills) = catalog(&["prototype", "tdd", "copywriting"]);
    let relations: Relations = serde_json::from_str(r#"{"skills":{"prototype":{"requires":["tdd"],"conflicts":["copywriting"],"scopes":["explicit"]}}}"#).unwrap();
    let report = route("Prototype the flow", &skills, &relations, 8000, 3).unwrap();
    assert_eq!(
        report
            .recommendations
            .iter()
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>(),
        ["tdd", "prototype"]
    );
    let report = route(
        "Use prototype and use copywriting",
        &skills,
        &relations,
        8000,
        3,
    )
    .unwrap();
    assert!(
        !(report.recommendations.iter().any(|r| r.name == "prototype")
            && report
                .recommendations
                .iter()
                .any(|r| r.name == "copywriting"))
    );
    let denied: Relations =
        serde_json::from_str(r#"{"skills":{"prototype":{"scopes":["project"]}}}"#).unwrap();
    let report = route("Prototype the flow", &skills, &denied, 8000, 3).unwrap();
    assert!(report.recommendations.is_empty());
    assert!(report.exclusions[0].reason.contains("scope"));
}

#[test]
fn rejects_cycles_and_missing_dependencies() {
    let (_dir, skills) = catalog(&["prototype", "tdd"]);
    let cycle: Relations = serde_json::from_str(
        r#"{"skills":{"prototype":{"requires":["tdd"]},"tdd":{"requires":["prototype"]}}}"#,
    )
    .unwrap();
    assert!(route("prototype", &skills, &cycle, 8000, 3).is_err());
    let missing: Relations =
        serde_json::from_str(r#"{"skills":{"prototype":{"requires":["missing"]}}}"#).unwrap();
    let report = route("prototype", &skills, &missing, 8000, 3).unwrap();
    assert!(report.recommendations.is_empty());
    assert!(report.exclusions[0].reason.contains("missing"));
}

#[test]
fn budgets_duplicates_and_stale_files_prevent_recommendations() {
    let (_dir, mut skills) = catalog(&["prototype", "tdd"]);
    let relations = Relations::default();
    let report = route("prototype", &skills, &relations, 1, 3).unwrap();
    assert!(report.recommendations.is_empty());
    assert!(report.exclusions[0].reason.contains("budget"));
    fs::write(&skills[0].path, "changed").unwrap();
    let report = route("prototype", &skills, &relations, 8000, 3).unwrap();
    assert!(report.recommendations.is_empty());
    assert!(report.exclusions[0].reason.contains("Stale"));
    skills.push(skills[0].clone());
    let report = route("prototype", &skills, &relations, 8000, 3).unwrap();
    assert!(report.exclusions[0].reason.contains("duplicate"));
}

#[test]
fn audit_preserves_scan_warnings_and_detects_drift() {
    let (dir, skills) = catalog(&["prototype"]);
    let bad = dir.path().join("bad");
    fs::create_dir(&bad).unwrap();
    fs::write(bad.join("SKILL.md"), "invalid").unwrap();
    let discovery = discover(&[Root {
        path: dir.path().into(),
        scope: "explicit".into(),
        explicit: true,
    }])
    .unwrap();
    let mut db = Registry::open(&dir.path().join("db")).unwrap();
    db.update("scope", discovery).unwrap();
    fs::write(&skills[0].path, "changed").unwrap();
    let report = db.audit("scope").unwrap();
    assert_eq!(report.indexed, 1);
    assert_eq!(report.scan_warnings.len(), 1);
    assert_eq!(report.stale_paths.len(), 1);
    assert_eq!(db.list("scope").unwrap().len(), 1);
}

#[test]
fn project_tags_are_explicit_and_required() {
    use skillpilot::routing::route_with_context;
    let (_dir, skills) = catalog(&["prototype"]);
    let relations: Relations =
        serde_json::from_str(r#"{"skills":{"prototype":{"requires_tags":["web"]}}}"#).unwrap();
    assert!(
        route("Prototype the flow", &skills, &relations, 8000, 3)
            .unwrap()
            .recommendations
            .is_empty()
    );
    assert_eq!(
        route_with_context(
            "Prototype the flow",
            &skills,
            &relations,
            8000,
            3,
            &["web".into()]
        )
        .unwrap()
        .recommendations
        .len(),
        1
    );
    assert!(
        route_with_context(
            "Prototype the flow",
            &skills,
            &relations,
            8000,
            3,
            &["Web".into()]
        )
        .is_err()
    );
}

#[test]
fn distinguishes_workflow_requests_from_mentions_and_negation() {
    let (_dir, skills) = catalog(&[
        "code-review",
        "diagnosing-bugs",
        "tdd",
        "copywriting",
        "obsidian-markdown",
        "prototype",
    ]);
    let names = |prompt| {
        let mut names: Vec<_> = route(prompt, &skills, &Relations::default(), 8000, 3)
            .unwrap()
            .recommendations
            .into_iter()
            .map(|r| r.name)
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        names("Look over this patch for regressions"),
        ["code-review"]
    );
    assert_eq!(
        names("Track down the cause of the crash"),
        ["diagnosing-bugs"]
    );
    assert_eq!(names("Prepare a tagline for the launch"), ["copywriting"]);
    assert_eq!(names("Explore a rough interaction"), ["prototype"]);
    assert_eq!(
        names("Write tests first, then implement the parser"),
        ["tdd"]
    );
    assert_eq!(
        names("Do not review code. Write marketing copy."),
        ["copywriting"]
    );
    assert_eq!(
        names("Review code but avoid writing tests"),
        ["code-review"]
    );
    assert_eq!(names("Debug this"), ["diagnosing-bugs"]);
    assert_eq!(names("Fix the bug"), ["diagnosing-bugs"]);
    for prompt in [
        "Explain what code review means",
        "We discussed Obsidian yesterday. Answer 2 + 2",
        "Rename the prototype button",
        "Rename the tdd folder",
        "Do not use tdd or code review",
        "Don't debug or write regression tests",
        "The code review happened yesterday",
        "The code review checklist mentions code",
        "The docs say use tdd",
        "DON’T debug or write regression tests",
        "DON'T debug or write regression tests",
    ] {
        assert!(names(prompt).is_empty(), "{prompt}");
    }
}

#[test]
fn explicit_skill_names_do_not_match_prefixes() {
    let (_dir, skills) = catalog(&["tdd", "tdd-helper", "tdd-helper-extra"]);
    let select = |prompt| {
        route(prompt, &skills, &Relations::default(), 8000, 3)
            .unwrap()
            .recommendations
            .into_iter()
            .map(|r| r.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(select("Use tdd-helper for this task"), ["tdd-helper"]);
    assert_eq!(select("Use tdd-helper-extra."), ["tdd-helper-extra"]);
    assert_eq!(select("Use tdd"), ["tdd"]);
    assert!(select("Do not, please use tdd-helper").is_empty());
}

#[test]
fn routes_ponytail_workflows_and_keeps_rtk_separate_from_skills() {
    let (_dir, skills) = catalog(&[
        "ponytail",
        "ponytail-audit",
        "ponytail-debt",
        "ponytail-gain",
        "ponytail-review",
        "ponytail-help",
        "diagnosing-bugs",
    ]);
    let run = |prompt| route(prompt, &skills, &Relations::default(), 8000, 3).unwrap();
    for (prompt, expected) in [
        ("Implement the feature", "ponytail"),
        ("Audit the entire codebase", "ponytail-audit"),
        ("List deferred shortcuts", "ponytail-debt"),
        ("Show ponytail savings", "ponytail-gain"),
        ("Review code for unnecessary complexity", "ponytail-review"),
        ("Show ponytail help", "ponytail-help"),
    ] {
        assert!(
            run(prompt)
                .recommendations
                .iter()
                .any(|r| r.name == expected),
            "{prompt}"
        );
    }
    let rtk = run("Use rtk");
    assert!(rtk.recommendations.is_empty());
    assert_eq!(rtk.tool_hints.len(), 1);
    assert!(run("Do not use rtk").tool_hints.is_empty());
    assert!(run("What is rtk?").tool_hints.is_empty());
    assert!(run("Rename the button").tool_hints.is_empty());
}

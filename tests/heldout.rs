//! Reproducible synthetic evaluation. Run explicitly with --ignored --nocapture.
use serde::Deserialize;
use skillpilot::discovery::{Root, discover};
use skillpilot::routing::{Relations, route};
use std::fs;
use std::time::Instant;
use tempfile::TempDir;

#[derive(Deserialize)]
struct Case {
    prompt: String,
    groups: Vec<Vec<String>>,
}

#[test]
#[ignore = "offline evaluation report, run with --ignored --nocapture"]
fn heldout_report() {
    evaluate(include_str!("fixtures/heldout.json"));
}

#[test]
#[ignore = "development evaluation report, run with --ignored --nocapture"]
fn development_report() {
    evaluate(include_str!("fixtures/development.json"));
}

fn evaluate(cases_json: &str) {
    let dir = TempDir::new().unwrap();
    let names = [
        "diagnosing-bugs",
        "tdd",
        "code-review",
        "ponytail-review",
        "copywriting",
        "obsidian-markdown",
        "prototype",
        "codebase-design",
        "domain-modeling",
        "writing-for-agents",
        "unslop",
    ];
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
    let cases: Vec<Case> = serde_json::from_str(cases_json).unwrap();
    let mut tp = 0;
    let mut fp = 0;
    let mut fn_count = 0;
    let mut exact = 0;
    let mut latency = Vec::new();
    for case in &cases {
        let start = Instant::now();
        let report = route(&case.prompt, &skills, &Relations::default(), 8000, 3).unwrap();
        latency.push(start.elapsed().as_micros());
        let selected: Vec<_> = report.recommendations.iter().map(|r| &r.name).collect();
        let hits = case
            .groups
            .iter()
            .filter(|group| group.iter().any(|name| selected.contains(&name)))
            .count();
        let extra = selected
            .iter()
            .filter(|name| !case.groups.iter().any(|group| group.contains(name)))
            .count();
        tp += hits;
        fp += extra;
        fn_count += case.groups.len() - hits;
        if hits == case.groups.len() && extra == 0 {
            exact += 1;
        } else {
            println!("Mismatch: {:?} => {:?}", case.prompt, selected);
        }
    }
    latency.sort_unstable();
    println!(
        "Cases={} exact={} group_hits={} extra_skills={} missed_groups={} p50_us={} p95_us={}",
        cases.len(),
        exact,
        tp,
        fp,
        fn_count,
        latency[(latency.len() - 1) / 2],
        latency[(latency.len() - 1) * 95 / 100]
    );
}

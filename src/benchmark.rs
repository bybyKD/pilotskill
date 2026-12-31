//! Offline evaluation using a versioned synthetic catalog and labeled cases.
use crate::discovery::{Root, discover, hash};
use crate::routing::{Relations, route};
use anyhow::{Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::fs;
use std::time::Instant;

#[derive(Clone, Copy, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Suite {
    Core,
    Stress,
    Holdout,
    All,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    prompt: String,
    groups: Vec<Vec<String>>,
    #[serde(default)]
    prohibited: Vec<String>,
}

#[derive(Serialize)]
pub struct CaseResult {
    pub id: String,
    pub selected: Vec<String>,
    pub missed_groups: Vec<Vec<String>>,
    pub extra: Vec<String>,
    pub prohibited: Vec<String>,
}

#[derive(Serialize)]
pub struct Latency {
    pub samples: usize,
    pub p50_us: u128,
    pub p95_us: u128,
}

#[derive(Serialize)]
pub struct SuiteReport {
    pub suite: String,
    pub cases: usize,
    pub exact_cases: usize,
    pub required_groups: usize,
    pub covered_groups: usize,
    pub missed_groups: usize,
    pub extra_recommendations: usize,
    pub prohibited_hits: usize,
    pub first_pass: Latency,
    pub warm: Latency,
    pub mismatches: Vec<CaseResult>,
}

#[derive(Serialize)]
pub struct Report {
    pub format_version: u32,
    pub catalog_version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub warm_iterations: usize,
    pub suites: Vec<SuiteReport>,
}

const CATALOG: &[(&str, &str)] = &[
    (
        "diagnosing-bugs",
        "Investigate defects, reproduce failures and identify root causes.",
    ),
    (
        "tdd",
        "Develop features with tests first and regression tests.",
    ),
    (
        "code-review",
        "Review code changes and pull requests for correctness.",
    ),
    (
        "ponytail-review",
        "Review a change for unnecessary complexity.",
    ),
    (
        "copywriting",
        "Write and refine landing page and marketing copy.",
    ),
    (
        "obsidian-markdown",
        "Edit Obsidian notes, callouts and links.",
    ),
    (
        "prototype",
        "Explore uncertain interactions with prototypes.",
    ),
    (
        "codebase-design",
        "Design module interfaces and architecture.",
    ),
    (
        "domain-modeling",
        "Clarify domain terms and model business rules.",
    ),
    ("writing-for-agents", "Write and edit agent instructions."),
    ("unslop", "Refine generic visual designs and dashboards."),
];

pub fn run(suite: Suite, iterations: usize) -> Result<Report> {
    ensure!(
        (1..=200).contains(&iterations),
        "iterations must be between 1 and 200"
    );
    let temp = tempfile::tempdir()?;
    for (name, description) in CATALOG {
        let dir = temp.path().join(name);
        fs::create_dir(&dir)?;
        fs::write(
            dir.join("SKILL.md"),
            format!(
                "---\nname: {name}\ndescription: {description}\n---\nSynthetic instructions.\n"
            ),
        )?;
    }
    let mut skills = discover(&[Root {
        path: temp.path().into(),
        scope: "explicit".into(),
        explicit: true,
    }])?
    .skills;
    // Stable synthetic IDs make tie-breaking independent of the temporary path.
    for skill in &mut skills {
        skill.id = hash(skill.name.as_bytes());
    }
    let mut suites = Vec::new();
    if matches!(suite, Suite::Core | Suite::All) {
        suites.push(evaluate(
            "core-v1",
            include_str!("../fixtures/benchmark/core-v1.json"),
            &skills,
            iterations,
        )?);
    }
    if matches!(suite, Suite::Stress | Suite::All) {
        suites.push(evaluate(
            "stress-v1",
            include_str!("../fixtures/benchmark/stress-v1.json"),
            &skills,
            iterations,
        )?);
    }
    if matches!(suite, Suite::Holdout | Suite::All) {
        suites.push(evaluate(
            "holdout-v1",
            include_str!("../fixtures/benchmark/holdout-v1.json"),
            &skills,
            iterations,
        )?);
    }
    Ok(Report {
        format_version: 1,
        catalog_version: "synthetic-v1",
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        warm_iterations: iterations,
        suites,
    })
}

fn evaluate(
    label: &str,
    data: &str,
    skills: &[crate::discovery::Skill],
    iterations: usize,
) -> Result<SuiteReport> {
    let cases: Vec<Case> = serde_json::from_str(data)?;
    ensure!(!cases.is_empty(), "empty benchmark suite");
    let mut first = Vec::new();
    let mut warm = Vec::new();
    let mut required = 0;
    let mut covered = 0;
    let mut extras = 0;
    let mut prohibited_hits = 0;
    let mut mismatches = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let start = Instant::now();
        let result = route(&case.prompt, skills, &Relations::default(), 8000, 3)?;
        first.push(start.elapsed().as_micros());
        let selected: Vec<_> = result.recommendations.into_iter().map(|r| r.name).collect();
        let mut used = vec![false; case.groups.len()];
        let mut extra = Vec::new();
        for name in &selected {
            if let Some((i, _)) = case
                .groups
                .iter()
                .enumerate()
                .find(|(i, group)| !used[*i] && group.contains(name))
            {
                used[i] = true;
            } else {
                extra.push(name.clone());
            }
        }
        let missed: Vec<_> = case
            .groups
            .iter()
            .zip(&used)
            .filter(|(_, hit)| !**hit)
            .map(|(g, _)| g.clone())
            .collect();
        let prohibited: Vec<_> = selected
            .iter()
            .filter(|n| case.prohibited.contains(n))
            .cloned()
            .collect();
        required += case.groups.len();
        covered += used.iter().filter(|v| **v).count();
        extras += extra.len();
        prohibited_hits += prohibited.len();
        if !missed.is_empty() || !extra.is_empty() || !prohibited.is_empty() {
            mismatches.push(CaseResult {
                id: format!("{label}-{:02}", index + 1),
                selected,
                missed_groups: missed,
                extra,
                prohibited,
            });
        }
    }
    for _ in 0..iterations {
        for case in &cases {
            let start = Instant::now();
            std::hint::black_box(route(&case.prompt, skills, &Relations::default(), 8000, 3)?);
            warm.push(start.elapsed().as_micros());
        }
    }
    let exact = cases.len() - mismatches.len();
    Ok(SuiteReport {
        suite: label.into(),
        cases: cases.len(),
        exact_cases: exact,
        required_groups: required,
        covered_groups: covered,
        missed_groups: required - covered,
        extra_recommendations: extras,
        prohibited_hits,
        first_pass: latency(first),
        warm: latency(warm),
        mismatches,
    })
}

fn latency(mut times: Vec<u128>) -> Latency {
    times.sort_unstable();
    let n = times.len();
    Latency {
        samples: n,
        p50_us: times[(n - 1) * 50 / 100],
        p95_us: times[(n - 1) * 95 / 100],
    }
}

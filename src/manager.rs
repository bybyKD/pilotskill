//! Local project detection, catalog recommendations and skill health.
use crate::{bundles, discovery, routing};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize, PartialEq)]
pub struct Detection {
    pub technologies: Vec<String>,
    pub suggested_presets: Vec<String>,
    pub evidence: Vec<String>,
}

pub fn detect(root: &Path) -> Result<Detection> {
    ensure!(root.is_dir(), "project directory does not exist");
    let mut technologies = Vec::new();
    let mut evidence = Vec::new();
    let mut presets = Vec::new();
    let mut add = |tech: &str, file: &str, preset: &str| {
        if !technologies.iter().any(|t| t == tech) {
            technologies.push(tech.to_owned());
        }
        evidence.push(file.to_owned());
        if !presets.iter().any(|p| p == preset) {
            presets.push(preset.to_owned());
        }
    };
    if root.join("Cargo.toml").is_file() {
        add("Rust", "Cargo.toml", "rust-dev");
    }
    if root.join("package.json").is_file() {
        let text = read_bounded(&root.join("package.json"))?;
        let value: serde_json::Value =
            serde_json::from_str(&text).context("invalid package.json")?;
        let has = |name: &str| {
            ["dependencies", "devDependencies", "peerDependencies"]
                .iter()
                .any(|key| value.get(key).and_then(|v| v.get(name)).is_some())
        };
        add("JavaScript", "package.json", "web-dev");
        if has("typescript") {
            add("TypeScript", "package.json:typescript", "web-dev");
        }
        if has("react") || has("next") {
            add("React", "package.json:react/next", "web-dev");
        }
        if has("express") || has("fastify") || has("@nestjs/core") {
            add("Node backend", "package.json:backend", "web-dev");
        }
    }
    for file in ["pyproject.toml", "requirements.txt", "setup.py"] {
        if root.join(file).is_file() {
            add("Python", file, "backend-dev");
            break;
        }
    }
    if root.join("go.mod").is_file() {
        add("Go", "go.mod", "backend-dev");
    }
    if root.join("pom.xml").is_file() || root.join("build.gradle").is_file() {
        add("JVM", "pom.xml/build.gradle", "backend-dev");
    }
    Ok(Detection {
        technologies,
        suggested_presets: presets,
        evidence,
    })
}

fn read_bounded(path: &Path) -> Result<String> {
    use std::io::Read;
    ensure!(
        fs::symlink_metadata(path)?.is_file(),
        "expected a regular file"
    );
    let mut text = String::new();
    fs::File::open(path)?
        .take(1_048_577)
        .read_to_string(&mut text)?;
    ensure!(text.len() <= 1_048_576, "project manifest too large");
    Ok(text)
}

#[derive(Serialize)]
pub struct Suggestion {
    pub name: String,
    pub reasons: Vec<String>,
    pub source: String,
    pub installed: bool,
}

#[derive(Serialize)]
pub struct Recommendations {
    pub project: Detection,
    pub suggestions: Vec<Suggestion>,
    pub note: &'static str,
}

/// Route against the pinned catalog, including skills that have not been installed.
pub fn recommend(
    prompt: &str,
    root: &Path,
    installed: &[discovery::Skill],
) -> Result<Recommendations> {
    let project = detect(root)?;
    let temp = tempfile::tempdir()?;
    let catalog = bundles::catalog()?;
    let mut skills = installed.to_vec();
    for item in &catalog {
        if skills.iter().any(|s| s.name == item.name) {
            continue;
        }
        let dir = temp.path().join(&item.name);
        fs::create_dir(&dir)?;
        fs::write(dir.join("SKILL.md"), bundles::skill_document(&item.name)?)?;
    }
    let discovered = discovery::discover(&[discovery::Root {
        path: temp.path().to_owned(),
        scope: "bundled".into(),
        explicit: true,
    }])?;
    skills.extend(discovered.skills);
    let route = routing::route(prompt, &skills, &Default::default(), 8000, 3)?;
    let mut suggestions: Vec<Suggestion> = route
        .recommendations
        .into_iter()
        .map(|r| {
            let bundled = catalog.iter().find(|s| s.name == r.name);
            Suggestion {
                name: r.name.clone(),
                reasons: r.reasons,
                source: bundled
                    .map(|s| s.source.clone())
                    .unwrap_or_else(|| r.path.display().to_string()),
                installed: installed.iter().any(|i| i.name == r.name),
            }
        })
        .collect();
    // Add a project-aware suggestion for an explicit implementation request.
    // General questions and mere technology mentions do not trigger a workflow.
    let words: std::collections::BTreeSet<_> = prompt
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    let action = ["build", "implement", "develop", "refactor"]
        .iter()
        .any(|w| words.contains(*w));
    let target = [
        "website",
        "app",
        "application",
        "api",
        "service",
        "feature",
        "module",
    ]
    .iter()
    .any(|w| words.contains(*w));
    if action
        && target
        && !project.technologies.is_empty()
        && suggestions.len() < 3
        && !suggestions.iter().any(|s| s.name == "ponytail")
        && let Some(skill) = catalog.iter().find(|s| s.name == "ponytail")
    {
        suggestions.push(Suggestion {
            name: skill.name.clone(),
            reasons: vec![format!(
                "Lean implementation for a project using {}",
                project.technologies.join(", ")
            )],
            source: skill.source.clone(),
            installed: installed.iter().any(|s| s.name == skill.name),
        });
    }
    // Reviewed external listings can be discovered without fetching their code.
    // Require several meaningful shared words for a fallback recommendation.
    if suggestions.len() < 3 {
        let stop = [
            "the", "and", "for", "with", "from", "this", "that", "your", "use", "when", "skill",
            "skills", "please", "build", "create", "write", "make", "help",
        ];
        let words = |text: &str| -> std::collections::BTreeSet<String> {
            text.split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= 3)
                .map(str::to_lowercase)
                .filter(|w| !stop.contains(&w.as_str()))
                .collect()
        };
        let query = words(prompt);
        let mut candidates = Vec::new();
        for skill in installed {
            if suggestions.iter().any(|s| s.name == skill.name) {
                continue;
            }
            let terms = words(&format!("{} {}", skill.name, skill.description));
            let overlap: Vec<_> = query.intersection(&terms).cloned().collect();
            if overlap.len() >= 3 {
                candidates.push((
                    overlap.len(),
                    Suggestion {
                        name: skill.name.clone(),
                        reasons: vec![format!("Matches local skill terms: {}", overlap.join(", "))],
                        source: skill.path.display().to_string(),
                        installed: true,
                    },
                ));
            }
        }
        for listing in crate::marketplace::listings()? {
            let name = listing.source.alias.clone();
            if suggestions.iter().any(|s| s.name == name) {
                continue;
            }
            let terms = words(&format!("{} {}", name, listing.description));
            let overlap: Vec<_> = query.intersection(&terms).cloned().collect();
            if overlap.len() >= 2 {
                candidates.push((
                    overlap.len(),
                    Suggestion {
                        name,
                        reasons: vec![format!(
                            "Matches reviewed listing terms: {}",
                            overlap.join(", ")
                        )],
                        source: format!(
                            "https://github.com/{}/tree/{}/{}",
                            listing.source.repository,
                            listing.source.reference,
                            listing.source.path
                        ),
                        installed: false,
                    },
                ));
            }
        }
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        suggestions.extend(
            candidates
                .into_iter()
                .take(3 - suggestions.len())
                .map(|(_, s)| s),
        );
    }
    Ok(Recommendations {
        project,
        suggestions,
        note: "Recommendations use pinned catalog entries and local skills. Install is always explicit.",
    })
}

#[derive(Serialize)]
pub struct Conflict {
    pub name: String,
    pub kind: &'static str,
    pub paths: Vec<PathBuf>,
    pub detail: String,
}

/// Report definite duplicate names and configured conflicts. Semantic conflicts
/// require human review and are never inferred from arbitrary instructions.
pub fn conflicts(
    skills: &[discovery::Skill],
    relations: &routing::Relations,
) -> Result<Vec<Conflict>> {
    use std::collections::BTreeMap;
    relations.validate()?;
    let mut by_name: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for s in skills {
        by_name
            .entry(s.name.to_lowercase())
            .or_default()
            .push(s.path.clone());
    }
    let mut result = Vec::new();
    for (name, paths) in &by_name {
        if paths.len() > 1 {
            result.push(Conflict {
                name: name.clone(),
                kind: "duplicate",
                paths: paths.clone(),
                detail: "Multiple skills share this name".into(),
            });
        }
        if let Some(rel) = relations.skills.get(name) {
            for other in &rel.conflicts {
                if let Some(other_paths) = by_name.get(&other.to_lowercase()) {
                    let mut both = paths.clone();
                    both.extend(other_paths.clone());
                    result.push(Conflict {
                        name: name.clone(),
                        kind: "declared conflict",
                        paths: both,
                        detail: format!("Reviewed relation conflicts with {other}"),
                    });
                }
            }
        }
    }
    // Similar descriptions flag possible overlap for review, never automatic removal.
    if skills.len() <= 512 {
        let terms = |description: &str| -> std::collections::BTreeSet<String> {
            description
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= 4)
                .map(str::to_lowercase)
                .collect()
        };
        for (i, a) in skills.iter().enumerate() {
            let left = terms(&a.description);
            for b in &skills[i + 1..] {
                if a.name.eq_ignore_ascii_case(&b.name) {
                    continue;
                }
                let right = terms(&b.description);
                let shared = left.intersection(&right).count();
                let union = left.union(&right).count();
                if shared >= 5 && union > 0 && shared * 100 >= union * 75 {
                    result.push(Conflict { name: a.name.clone(), kind: "possible overlap",
                        paths: vec![a.path.clone(), b.path.clone()],
                        detail: format!("Descriptions resemble each other: {} and {}. Review instructions manually.", a.name, b.name) });
                }
            }
        }
    }
    Ok(result)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct EvaluationCase {
    id: String,
    prompt: String,
    expected: Vec<String>,
    #[serde(default)]
    prohibited: Vec<String>,
}

pub fn evaluate(
    file: &Path,
    root: &Path,
    installed: &[discovery::Skill],
) -> Result<serde_json::Value> {
    ensure!(
        fs::symlink_metadata(file)?.is_file() && fs::metadata(file)?.len() <= 1_048_576,
        "invalid evaluation file"
    );
    let cases: Vec<EvaluationCase> = serde_json::from_slice(&fs::read(file)?)?;
    ensure!(
        !cases.is_empty() && cases.len() <= 200,
        "provide 1 to 200 labeled cases"
    );
    let mut ids = std::collections::BTreeSet::new();
    let mut exact = 0;
    let mut violations = 0;
    let mut results = Vec::new();
    for case in &cases {
        ensure!(
            !case.id.is_empty() && case.id.len() <= 80 && ids.insert(&case.id),
            "invalid or duplicate case id"
        );
        ensure!(case.expected.len() <= 3, "at most three expected skills");
        let rec = recommend(&case.prompt, root, installed)?;
        let selected: Vec<_> = rec.suggestions.iter().map(|s| s.name.clone()).collect();
        let actual: std::collections::BTreeSet<_> = selected.iter().cloned().collect();
        let expected: std::collections::BTreeSet<_> = case.expected.iter().cloned().collect();
        let prohibited: Vec<_> = selected
            .iter()
            .filter(|s| case.prohibited.contains(s))
            .collect();
        let matched = actual == expected;
        if matched {
            exact += 1;
        }
        violations += prohibited.len();
        results.push(serde_json::json!({"id":case.id, "selected":selected, "expected":case.expected, "exact":matched, "prohibited":prohibited}));
    }
    Ok(
        serde_json::json!({"cases":cases.len(), "exact":exact, "prohibited_hits":violations, "results":results,
        "note":"Deterministic evaluation of supplied labels. No model calls or prompts are recorded."}),
    )
}

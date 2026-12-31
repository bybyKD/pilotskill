//! Deterministic, local recommendations. Skill text is never executed or included in advice.
use crate::discovery::{Skill, verify_skill};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relations {
    /// Reviewed relationships keyed by the exact frontmatter name (case insensitive).
    pub skills: BTreeMap<String, Relation>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relation {
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    /// Empty means any discovered scope.
    #[serde(default)]
    pub scopes: Vec<String>,
    /// All of these explicitly supplied project tags must be present.
    #[serde(default)]
    pub requires_tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Recommendation {
    pub id: String,
    pub name: String,
    pub path: std::path::PathBuf,
    pub scope: String,
    pub score: u32,
    pub estimated_tokens: usize,
    pub reasons: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Exclusion {
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct Route {
    pub recommendations: Vec<Recommendation>,
    pub exclusions: Vec<Exclusion>,
    pub estimated_tokens: usize,
    pub token_budget: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tool_hints: Vec<&'static str>,
}

mod intent;

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn key(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

impl Relations {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.skills.len() <= 128, "too many skill relations");
        let mut normalized = BTreeSet::new();
        for (name, relation) in &self.skills {
            ensure!(
                !name.trim().is_empty() && name.len() <= 128,
                "invalid relation name"
            );
            ensure!(
                normalized.insert(key(name)),
                "duplicate relation name: {name}"
            );
            ensure!(
                relation.requires.len() <= 16
                    && relation.conflicts.len() <= 32
                    && relation.scopes.len() <= 4
                    && relation.requires_tags.len() <= 16,
                "too many relationships for {name}"
            );
            for tag in &relation.requires_tags {
                ensure!(valid_tag(tag), "invalid project tag: {tag}");
            }
            for scope in &relation.scopes {
                ensure!(
                    matches!(scope.as_str(), "project" | "user" | "admin" | "explicit"),
                    "invalid scope: {scope}"
                );
            }
            for other in relation.requires.iter().chain(&relation.conflicts) {
                ensure!(
                    !other.trim().is_empty() && other.len() <= 128 && key(other) != key(name),
                    "invalid relationship for {name}"
                );
            }
        }
        let map = self.normalized();
        let mut done = BTreeSet::new();
        for name in map.keys() {
            visit(name, &map, &mut BTreeSet::new(), &mut done)?;
        }
        Ok(())
    }

    fn normalized(&self) -> BTreeMap<String, &Relation> {
        self.skills
            .iter()
            .map(|(name, rel)| (key(name), rel))
            .collect()
    }
}

fn visit(
    name: &str,
    map: &BTreeMap<String, &Relation>,
    visiting: &mut BTreeSet<String>,
    done: &mut BTreeSet<String>,
) -> Result<()> {
    if done.contains(name) {
        return Ok(());
    }
    ensure!(
        visiting.insert(name.into()),
        "dependency cycle involving {name}"
    );
    if let Some(relation) = map.get(name) {
        for dependency in &relation.requires {
            visit(&key(dependency), map, visiting, done)?;
        }
    }
    visiting.remove(name);
    done.insert(name.into());
    Ok(())
}

struct Candidate<'a> {
    skill: &'a Skill,
    score: u32,
    reasons: Vec<String>,
}

fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn route(
    prompt: &str,
    skills: &[Skill],
    relations: &Relations,
    token_budget: usize,
    max_skills: usize,
) -> Result<Route> {
    route_with_context(prompt, skills, relations, token_budget, max_skills, &[])
}

/// Route using caller-supplied project tags. Missing tags never imply compatibility.
pub fn route_with_context(
    prompt: &str,
    skills: &[Skill],
    relations: &Relations,
    token_budget: usize,
    max_skills: usize,
    project_tags: &[String],
) -> Result<Route> {
    ensure!(
        project_tags.len() <= 64 && project_tags.iter().all(|tag| valid_tag(tag)),
        "invalid project tags"
    );
    ensure!(prompt.len() <= 16_384, "prompt exceeds 16384 bytes");
    ensure!(
        (1..=100_000).contains(&token_budget),
        "token budget must be between 1 and 100000"
    );
    ensure!(
        (1..=3).contains(&max_skills),
        "maximum skills must be between 1 and 3"
    );
    relations.validate()?;
    let relation_map = relations.normalized();
    let prompt_words = words(prompt);
    let intents = intent::Intents::new(prompt);
    let prompt_set: BTreeSet<_> = prompt_words.iter().collect();
    let mut by_name: BTreeMap<String, Vec<&Skill>> = BTreeMap::new();
    for skill in skills {
        by_name.entry(key(&skill.name)).or_default().push(skill);
    }
    let mut candidates = Vec::new();
    let mut exclusions = Vec::new();
    for (name, entries) in &by_name {
        let reasons = intents.reasons(name);
        if reasons.is_empty() {
            continue;
        }
        if entries.len() != 1 {
            exclusions.push(Exclusion {
                name: name.clone(),
                reason: "Ambiguous duplicate name".into(),
            });
            continue;
        }
        let skill = entries[0];
        let text_words: BTreeSet<_> = words(&format!("{} {}", skill.name, skill.description))
            .into_iter()
            .collect();
        let overlap = text_words
            .iter()
            .filter(|w| prompt_set.contains(w))
            .count()
            .min(10) as u32;
        let score = 100 + 10 * (reasons.len() as u32 - 1) + overlap;
        candidates.push(Candidate {
            skill,
            score,
            reasons,
        });
    }
    candidates.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.skill.id.cmp(&b.skill.id))
    });
    let mut selected: Vec<Recommendation> = Vec::new();
    let mut selected_names = BTreeSet::new();
    let mut total = 0;
    let mut covered = BTreeSet::new();
    for candidate in candidates {
        if candidate
            .reasons
            .iter()
            .all(|reason| covered.contains(reason))
        {
            continue;
        }
        let name = key(&candidate.skill.name);
        if selected_names.contains(&name) {
            continue;
        }
        let mut pending = Vec::new();
        let mut seen = BTreeSet::new();
        let result = collect(
            &name,
            &by_name,
            &relation_map,
            project_tags,
            &selected_names,
            &mut seen,
            &mut pending,
        );
        if let Err(error) = result {
            exclusions.push(Exclusion {
                name,
                reason: error.to_string(),
            });
            continue;
        }
        if selected.len() + pending.len() > max_skills {
            exclusions.push(Exclusion {
                name,
                reason: "Skill count limit".into(),
            });
            continue;
        }
        let mut next = Vec::new();
        let mut cost = 0;
        let mut failure = None;
        for skill in pending {
            match verify_skill(skill) {
                Ok(bytes) => {
                    let estimate = (bytes as usize).div_ceil(4).max(1);
                    cost += estimate;
                    let is_root = key(&skill.name) == name;
                    next.push(Recommendation {
                        id: skill.id.clone(),
                        name: skill.name.clone(),
                        path: skill.path.clone(),
                        scope: skill.scope.clone(),
                        score: if is_root { candidate.score } else { 0 },
                        estimated_tokens: estimate,
                        reasons: if is_root {
                            candidate.reasons.clone()
                        } else {
                            vec![format!("Required by {name}")]
                        },
                    });
                }
                Err(error) => {
                    failure = Some(format!(
                        "Stale or unavailable skill {}: {error}",
                        skill.name
                    ));
                    break;
                }
            }
        }
        if let Some(reason) = failure {
            exclusions.push(Exclusion { name, reason });
            continue;
        }
        if total + cost > token_budget {
            exclusions.push(Exclusion {
                name,
                reason: "Estimated context exceeds budget".into(),
            });
            continue;
        }
        for rec in next {
            selected_names.insert(key(&rec.name));
            selected.push(rec);
        }
        total += cost;
        covered.extend(candidate.reasons);
    }
    Ok(Route {
        recommendations: selected,
        exclusions,
        estimated_tokens: total,
        token_budget,
        tool_hints: if intents.requests_rtk() {
            vec![
                "If available, use the RTK hook or CLI for supported commands. Read full output when needed.",
            ]
        } else {
            Vec::new()
        },
    })
}

fn collect<'a>(
    name: &str,
    skills: &BTreeMap<String, Vec<&'a Skill>>,
    relations: &BTreeMap<String, &Relation>,
    project_tags: &[String],
    selected: &BTreeSet<String>,
    seen: &mut BTreeSet<String>,
    pending: &mut Vec<&'a Skill>,
) -> Result<()> {
    if selected.contains(name) || !seen.insert(name.into()) {
        return Ok(());
    }
    let entries = skills
        .get(name)
        .with_context(|| format!("Required skill {name} is missing"))?;
    ensure!(entries.len() == 1, "Ambiguous duplicate name {name}");
    let skill = entries[0];
    let relation = relations.get(name);
    if let Some(rel) = relation {
        ensure!(
            rel.requires_tags
                .iter()
                .all(|tag| project_tags.contains(tag)),
            "Missing project tags for {name}"
        );
        ensure!(
            rel.scopes.is_empty() || rel.scopes.contains(&skill.scope),
            "Incompatible scope for {name}"
        );
    }
    for other in selected
        .iter()
        .chain(seen.iter().filter(|n| n.as_str() != name))
    {
        let conflicts = |a: &str, b: &str| {
            relations
                .get(a)
                .is_some_and(|r| r.conflicts.iter().any(|n| key(n) == b))
        };
        ensure!(
            !conflicts(name, other) && !conflicts(other, name),
            "Conflict between {name} and {other}"
        );
    }
    if let Some(rel) = relation {
        let mut dependencies: Vec<_> = rel.requires.iter().map(|n| key(n)).collect();
        dependencies.sort();
        for dependency in dependencies {
            collect(
                &dependency,
                skills,
                relations,
                project_tags,
                selected,
                seen,
                pending,
            )?;
        }
    }
    pending.push(skill);
    Ok(())
}

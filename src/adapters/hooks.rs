//! Fail-open Codex command hooks. Stdout is always a single JSON object.
use super::AdapterConfig;
use crate::discovery::hash;
use crate::registry::Registry;
use crate::routing;
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;
use std::sync::mpsc;
use std::time::Duration;

const MAX_INPUT: u64 = 131_072;
const DEADLINE: Duration = Duration::from_millis(500);
const MAX_CONTEXT_BYTES: usize = 1000;

#[derive(Debug, Clone, Copy)]
pub enum Event {
    UserPromptSubmit,
    PostToolUse,
}

#[derive(Deserialize)]
struct Input {
    hook_event_name: String,
    cwd: String,
    session_id: Option<String>,
    turn_id: Option<String>,
    prompt: Option<String>,
    tool_name: Option<String>,
    tool_input: Option<Value>,
}

fn correlation(input: &Input) -> Option<String> {
    let (session, turn) = (input.session_id.as_ref()?, input.turn_id.as_ref()?);
    if session.is_empty() || turn.is_empty() || session.len() > 256 || turn.len() > 256 {
        return None;
    }
    Some(hash(&serde_json::to_vec(&(session, turn)).ok()?))
}

/// Run input parsing and local work under a wall-clock deadline, including stdin reads.
/// A timed-out worker is abandoned when the command process exits.
pub fn run(config: AdapterConfig, event: Event) {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<Value> {
            let mut bytes = Vec::new();
            std::io::stdin()
                .take(MAX_INPUT + 1)
                .read_to_end(&mut bytes)?;
            ensure!(bytes.len() as u64 <= MAX_INPUT, "hook input too large");
            let input: Input = serde_json::from_slice(&bytes)?;
            handle(&config, event, input)
        })();
        let _ = send.send(result.unwrap_or_else(|_| json!({})));
    });
    let output = receive.recv_timeout(DEADLINE).unwrap_or_else(|_| json!({}));
    println!("{}", output);
}

fn handle(config: &AdapterConfig, event: Event, input: Input) -> Result<Value> {
    let expected = match event {
        Event::UserPromptSubmit => "UserPromptSubmit",
        Event::PostToolUse => "PostToolUse",
    };
    ensure!(input.hook_event_name == expected, "unexpected hook event");
    if matches!(event, Event::PostToolUse) && !config.record {
        return Ok(json!({}));
    }
    let scope = config.scope(Some(&input.cwd))?;
    match event {
        Event::UserPromptSubmit => {
            let prompt = input.prompt.as_deref().unwrap_or_default();
            let skills = Registry::read_only(&config.db)?.list(&scope)?;
            let report = routing::route(prompt, &skills, &config.relations()?, 8000, 3)?;
            let mut context = String::from(
                "SkillPilot suggestions are advisory. Review the relevant skill instructions if useful. Paths are percent-encoded.\n",
            );
            let mut ids = Vec::new();
            for rec in report.recommendations {
                if rec.name.len() > 64
                    || !rec
                        .name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                {
                    continue;
                }
                let Some(path) = rec.path.to_str() else {
                    continue;
                };
                let encoded = encode_path(path);
                let line = format!("- {} {} ({})\n", rec.name, rec.id, encoded);
                if context.len() + line.len() > MAX_CONTEXT_BYTES {
                    continue;
                }
                context.push_str(&line);
                ids.push(rec.id);
            }
            for hint in &report.tool_hints {
                if context.len() + hint.len() < MAX_CONTEXT_BYTES {
                    context.push_str(hint);
                    context.push('\n');
                }
            }
            if config.record {
                // Recording is best effort and never controls the advice.
                if let Ok(mut registry) = Registry::open(&config.db) {
                    let _ = registry.record_run(&scope, correlation(&input).as_deref(), &ids);
                }
            }
            if ids.is_empty() && report.tool_hints.is_empty() {
                return Ok(json!({}));
            }
            Ok(
                json!({"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":context}}),
            )
        }
        Event::PostToolUse => {
            let Some(correlation) = correlation(&input) else {
                return Ok(json!({}));
            };
            if input.tool_name.as_deref() != Some("Bash") {
                return Ok(json!({}));
            }
            let command = input
                .tool_input
                .as_ref()
                .and_then(|v| v.get("command"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            Registry::read_only(&config.db)?;
            let registry = Registry::open(&config.db)?;
            if let Some(run) = registry.correlated_paths(&scope, &correlation)? {
                let ids: Vec<_> = run
                    .paths
                    .into_iter()
                    .filter(|(_, path)| references_path(command, path))
                    .map(|(id, _)| id)
                    .collect();
                registry.record_references(&run.id, &ids)?;
            }
            Ok(json!({}))
        }
    }
}

fn encode_path(path: &str) -> String {
    let mut result = String::new();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'_' | b'-') {
            result.push(byte as char);
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}

// A literal path reference is weak evidence, even when the tool succeeded.
fn references_path(command: &str, path: &str) -> bool {
    command.match_indices(path).any(|(start, _)| {
        let before = &command[..start];
        let after = &command[start + path.len()..];
        let boundary =
            |c: char| c.is_whitespace() || matches!(c, '\'' | '"' | '`' | '=' | '(' | ')');
        before.chars().next_back().is_none_or(boundary) && after.chars().next().is_none_or(boundary)
    })
}

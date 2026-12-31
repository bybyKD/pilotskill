//! Local, self-contained HTML reports from explicitly supplied measurements.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    configuration: String,
    task: String,
    input_tokens: u64,
    cached_input_tokens: u64,
    output_tokens: u64,
    checks_passed: u64,
    checks_total: u64,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn load(input: Option<&Path>) -> Result<Vec<Measurement>> {
    let rows: Vec<Measurement> = match input {
        Some(path) => {
            ensure!(
                fs::symlink_metadata(path)?.is_file() && fs::metadata(path)?.len() <= 1_048_576,
                "invalid measurements file"
            );
            let bytes = fs::read(path)?;
            let value: serde_json::Value = serde_json::from_slice(&bytes)?;
            if let Some(runs) = value.get("runs").and_then(|v| v.as_array()) {
                let mut rows = Vec::new();
                for run in runs {
                    if run["status"].as_str() != Some("completed") {
                        continue;
                    }
                    let usage = &run["usage"];
                    let number = |v: &serde_json::Value, key: &str| -> Result<u64> {
                        v[key]
                            .as_u64()
                            .ok_or_else(|| anyhow::anyhow!("missing numeric {key}"))
                    };
                    let quality = run["quality_check_passed"]
                        .as_bool()
                        .ok_or_else(|| anyhow::anyhow!("missing quality result"))?;
                    let preserved = run["original_test_preserved"]
                        .as_bool()
                        .ok_or_else(|| anyhow::anyhow!("missing test result"))?;
                    rows.push(Measurement {
                        configuration: run["arm"].as_str().unwrap_or("unknown").into(),
                        task: run["task"].as_str().unwrap_or("unknown").into(),
                        input_tokens: number(usage, "input_tokens")?,
                        cached_input_tokens: number(usage, "cached_input_tokens")?,
                        output_tokens: number(usage, "output_tokens")?,
                        checks_passed: u64::from(quality) + u64::from(preserved),
                        checks_total: 2,
                    });
                }
                rows
            } else {
                serde_json::from_value(value)?
            }
        }
        None => Vec::new(),
    };
    ensure!(rows.len() <= 1000, "too many measurements");
    for row in &rows {
        ensure!(
            row.checks_passed <= row.checks_total && row.cached_input_tokens <= row.input_tokens,
            "invalid measurement counts"
        );
    }
    Ok(rows)
}

pub fn write(input: Option<&Path>, output: &Path) -> Result<()> {
    let rows = load(input)?;
    let mut html = String::from(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>PilotSkill results</title><style>body{font:16px system-ui;background:#141719;color:#eee;max-width:960px;margin:3rem auto;padding:0 1rem}table{width:100%;border-collapse:collapse}td,th{text-align:left;padding:.7rem;border-bottom:1px solid #45494c}.bar{height:9px;background:#b5dd74;border-radius:4px}small{color:#b8c1bc}h1{letter-spacing:-.04em}</style><h1>PilotSkill results</h1><p>Measured task outcomes and token counts. Total input includes cached input, which is shown separately.</p>",
    );
    if rows.is_empty() {
        html.push_str("<p>No measurements supplied. Pass a JSON file with --measurements to populate this report.</p>");
    } else {
        let max = rows
            .iter()
            .map(|r| r.input_tokens.saturating_add(r.output_tokens))
            .max()
            .unwrap_or(1)
            .max(1);
        let mut totals = std::collections::BTreeMap::<String, (u64, u64, u64, u64)>::new();
        for row in &rows {
            let t = totals.entry(row.configuration.clone()).or_default();
            t.0 = t.0.saturating_add(row.input_tokens);
            t.1 = t.1.saturating_add(row.output_tokens);
            t.2 = t.2.saturating_add(row.checks_passed);
            t.3 = t.3.saturating_add(row.checks_total);
        }
        html.push_str("<h2>Configuration totals</h2><table><tr><th>Configuration</th><th>Input</th><th>Output</th><th>Checks</th></tr>");
        for (name, (input, output, passed, total)) in totals {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{input}</td><td>{output}</td><td>{passed}/{total}</td></tr>",
                escape(&name)
            ));
        }
        html.push_str("</table><h2>Task results</h2>");
        html.push_str("<table><thead><tr><th>Configuration / task</th><th>Input</th><th>Cached input</th><th>Output</th><th>Checks</th><th>Input + output</th></tr></thead><tbody>");
        for r in rows {
            ensure!(
                r.checks_passed <= r.checks_total && r.cached_input_tokens <= r.input_tokens,
                "invalid measurement counts"
            );
            let pct =
                (r.input_tokens.saturating_add(r.output_tokens) as f64 / max as f64 * 100.0) as u32;
            html.push_str(&format!("<tr><td>{}<br><small>{}</small></td><td>{}</td><td>{}</td><td>{}</td><td>{}/{}</td><td><div class=\"bar\" style=\"width:{pct}%\"></div></td></tr>", escape(&r.configuration), escape(&r.task), r.input_tokens, r.cached_input_tokens, r.output_tokens, r.checks_passed, r.checks_total));
        }
        html.push_str("</tbody></table>");
    }
    html.push_str("<p><small>Counts alone do not establish quality improvements or subscription quota savings.</small></p></html>");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    file.write_all(html.as_bytes())?;
    Ok(())
}

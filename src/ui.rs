//! Interactive terminal catalog browser.
use crate::bundles;
use anyhow::{Result, ensure};
use std::{
    io::{self, IsTerminal, Write},
    path::Path,
};

fn prompt(label: &str) -> Result<String> {
    eprint!("{label}");
    io::stderr().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

pub fn browse(root: &Path) -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stderr().is_terminal(),
        "interactive browser requires a terminal"
    );
    let catalog = bundles::catalog()?;
    let mut query = String::new();
    loop {
        let hits: Vec<_> = catalog
            .iter()
            .filter(|s| {
                format!("{} {} {}", s.name, s.pack, s.license)
                    .to_lowercase()
                    .contains(&query.to_lowercase())
            })
            .collect();
        eprintln!("\nPilotSkill · {} matching skills", hits.len());
        for (i, s) in hits.iter().enumerate() {
            eprintln!("  {:>2}. {} [{} · {}]", i + 1, s.name, s.pack, s.license);
        }
        let input = prompt("Number to preview, /search, or q to quit > ")?;
        if input == "q" || input.is_empty() {
            return Ok(());
        }
        if let Some(search) = input.strip_prefix('/') {
            query = search.into();
            continue;
        }
        let Some(skill) = input
            .parse::<usize>()
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| hits.get(i))
        else {
            eprintln!("Choose a listed number.");
            continue;
        };
        let plan = bundles::plan(bundles::Action::Install, &skill.name, root)?;
        eprintln!("{}", serde_json::to_string_pretty(&plan)?);
        if let Some(approval) = plan.approval.as_deref()
            && prompt("Install this skill? [y/N] > ")? == "y"
        {
            bundles::execute(bundles::Action::Install, &skill.name, root, approval)?;
            eprintln!("Installed.");
        }
    }
}

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use serde::Serialize;
use skillpilot::adapters::{self, AdapterConfig, hooks::Event};
use skillpilot::benchmark::{self, Suite};
use skillpilot::discovery::{discover, roots, scope_key};
use skillpilot::installer::{Action, Installer};
use skillpilot::registry::{Registry, check_fts5};
use skillpilot::routing;
use skillpilot::{bundles, dashboard, manager, marketplace, profiles, sources, ui, web};
use std::io::{BufRead, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "pilotskill",
    version,
    about = "Codex skill orchestrator with local, explainable recommendations"
)]
struct Cli {
    /// Registry database path (or set SKILLPILOT_DB)
    #[arg(long, global = true)]
    db: Option<PathBuf>,
    /// Working directory used to resolve project skills
    #[arg(long, global = true)]
    cwd: Option<PathBuf>,
    /// Additional trusted skill root, repeatable
    #[arg(long, global = true)]
    root: Vec<PathBuf>,
    /// Search only explicit roots
    #[arg(long, global = true)]
    no_default_roots: bool,
    /// Print machine-readable JSON
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Try routing on a temporary sample catalog without setup
    Demo {
        #[arg(long, default_value = "Diagnose the bug and write regression tests")]
        prompt: String,
    },
    /// Preview recommendations from current skill files without writing a registry
    Preview {
        /// Task description; read one line from stdin when omitted
        #[arg(num_args = 0..)]
        prompt: Vec<String>,
    },
    /// Scan skill roots and update the local registry
    Scan,
    /// Search the last scan for this working scope
    Search {
        /// Search terms
        #[arg(required = true, num_args = 1..)]
        query: Vec<String>,
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=100))]
        limit: u32,
    },
    /// Manage indexed skills
    Skills {
        #[command(subcommand)]
        command: SkillsCommand,
    },
    /// Manage explicitly trusted GitHub skill sources
    Sources {
        #[command(subcommand)]
        command: SourcesCommand,
    },
    /// Open the interactive skill browser
    Ui {
        #[arg(long)]
        skills_dir: Option<PathBuf>,
    },
    /// Serve a local browser workspace on 127.0.0.1
    Web {
        /// Local port, or 0 to select an available port
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Skill destination (default: project .agents/skills)
        #[arg(long)]
        skills_dir: Option<PathBuf>,
        /// Optional local measurement report
        #[arg(long)]
        measurements: Option<PathBuf>,
    },
    /// Export or apply a reproducible team profile
    Profile {
        #[command(subcommand)]
        command: ProfileCommand,
    },
    /// Write a local HTML dashboard from measured results
    Dashboard {
        #[arg(long)]
        measurements: Option<PathBuf>,
        #[arg(long)]
        output: PathBuf,
    },
    /// Browse the curated catalog and prepare a creator submission
    Marketplace {
        #[command(subcommand)]
        command: MarketplaceCommand,
    },
    /// Recommend up to three skills for a task
    Route {
        /// Task description
        #[arg(required = true, num_args = 1..)]
        prompt: Vec<String>,
        /// Reviewed relationship rules in JSON
        #[arg(long)]
        relations: Option<PathBuf>,
        /// Estimated total skill file tokens
        #[arg(long, default_value_t = 8000, value_parser = clap::value_parser!(u32).range(1..=100000))]
        budget: u32,
        /// Project tag for reviewed compatibility rules, repeatable
        #[arg(long)]
        project_tag: Vec<String>,
        /// Maximum number of skills
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u32).range(1..=3))]
        max_skills: u32,
    },
    /// Evaluate routing on offline synthetic fixtures
    Benchmark {
        #[arg(long, value_enum, default_value_t = Suite::All)]
        suite: Suite,
        /// Warm repetitions per case
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=200))]
        iterations: u32,
    },
    /// Preview or apply the PilotSkill installation
    Install(ManageOptions),
    /// Preview or apply a local binary update
    Update(ManageOptions),
    /// Preview or restore the last transaction
    Rollback(ManageOptions),
    /// Preview or remove owned integration entries
    Uninstall(ManageOptions),
    /// Inspect the installation without changing files
    Status {
        #[arg(long)]
        codex_home: Option<PathBuf>,
    },
    /// Serve local MCP tools over stdio
    Mcp {
        /// Enable local recording and explicit feedback
        #[arg(long)]
        record: bool,
        /// Reviewed relationship rules in JSON
        #[arg(long)]
        relations: Option<PathBuf>,
    },
    /// Run a fail-open Codex command hook
    Hook {
        /// Enable minimal local evidence recording
        #[arg(long)]
        record: bool,
        /// Reviewed relationship rules in JSON
        #[arg(long)]
        relations: Option<PathBuf>,
        #[command(subcommand)]
        event: HookCommand,
    },
    /// Summarize opt-in local evidence
    Stats,
    /// Record an explicit rating for a recorded run
    Feedback {
        run_id: String,
        #[arg(value_parser = ["helpful", "unhelpful", "unknown"])]
        rating: String,
    },
    /// Delete old local evidence in this scope
    Evidence {
        #[command(subcommand)]
        command: EvidenceCommand,
    },
    /// Check FTS5, database health and discovered roots without changing files
    Doctor,
}

#[derive(Args)]
struct ManageOptions {
    /// Codex home directory (defaults to CODEX_HOME or ~/.codex)
    #[arg(long)]
    codex_home: Option<PathBuf>,
    /// Apply the exact preview identified by this approval hash
    #[arg(long)]
    approve: Option<String>,
}

#[derive(Subcommand)]
enum HookCommand {
    UserPromptSubmit,
    PostToolUse,
}

#[derive(Subcommand)]
enum EvidenceCommand {
    /// Delete all evidence in this working scope
    Clear {
        #[arg(long)]
        confirm: bool,
    },
    Purge {
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..=36500))]
        older_than_days: u32,
        #[arg(long)]
        confirm: bool,
    },
}

#[derive(Subcommand)]
enum SkillsCommand {
    /// List skills in the last successful scan
    List,
    /// Report duplicates, scan warnings and changed files
    Audit,
    /// List bundled skill packs and their upstream licenses
    Packs,
    /// List curated combinations for common project types
    Presets,
    /// Detect project technologies from local manifests
    Detect,
    /// Recommend installed and bundled skills for a task
    Recommend {
        #[arg(required = true, num_args = 1..)]
        prompt: Vec<String>,
    },
    /// Report duplicates and reviewed conflicts
    Doctor {
        #[arg(long)]
        relations: Option<PathBuf>,
    },
    /// Compare pinned bundled skills with their upstream Git trees
    CheckBundles {
        #[arg(default_value = "all")]
        selection: String,
    },
    /// Evaluate routing against user-labeled cases
    Evaluate {
        #[arg(long)]
        cases: PathBuf,
    },
    /// Check a trusted source for changes without installing
    Check(SourceOptions),
    /// Install or update a trusted source after reviewing its preview
    Fetch(SourceOptions),
    /// Update an unchanged managed skill from its trusted source
    Update(SourceOptions),
    /// Preview or install a bundled pack or skill
    Install(BundleOptions),
    /// Preview or remove unchanged PilotSkill-managed bundled skills
    Uninstall(BundleOptions),
}

#[derive(Subcommand)]
enum SourcesCommand {
    /// List explicitly trusted sources
    List {
        #[arg(long)]
        state_dir: Option<PathBuf>,
    },
    /// Preview or trust a GitHub skill directory
    Add {
        alias: String,
        repository: String,
        #[arg(long)]
        path: String,
        #[arg(long, default_value = "main")]
        reference: String,
        #[arg(long)]
        state_dir: Option<PathBuf>,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Args)]
struct SourceOptions {
    alias: String,
    #[arg(long)]
    state_dir: Option<PathBuf>,
    #[arg(long)]
    skills_dir: Option<PathBuf>,
    /// Apply the exact network preview
    #[arg(long)]
    approve: Option<String>,
}

#[derive(Subcommand)]
enum ProfileCommand {
    /// Save a pinned preset as a shareable profile
    Export {
        preset: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// Preview or apply a profile using the bundled catalog
    Apply {
        file: PathBuf,
        #[arg(long)]
        skills_dir: Option<PathBuf>,
        #[arg(long, conflicts_with = "approve")]
        yes: bool,
        #[arg(long)]
        approve: Option<String>,
    },
}

#[derive(Subcommand)]
enum MarketplaceCommand {
    /// Search the pinned, reviewed catalog
    List {
        #[arg(default_value = "")]
        query: String,
    },
    /// Preview or install a reviewed, pinned external listing
    Install(SourceOptions),
    /// Prepare a GitHub issue URL for a maintainer-reviewed submission
    Submit {
        repository: String,
        #[arg(long)]
        path: String,
        #[arg(long)]
        reference: String,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Agent {
    Codex,
    Claude,
}

#[derive(Args)]
struct BundleOptions {
    /// Pack name, preset name, skill name, or all
    selection: String,
    /// Destination skill root (defaults to ~/.agents/skills)
    #[arg(long, conflicts_with_all = ["agent", "project"])]
    skills_dir: Option<PathBuf>,
    /// Select the agent skill directory (default Codex)
    #[arg(long, value_enum)]
    agent: Option<Agent>,
    /// Install into the project instead of the home directory
    #[arg(long)]
    project: bool,
    /// Apply the exact preview identified by this hash
    #[arg(long, conflicts_with = "yes")]
    approve: Option<String>,
    /// Apply the current preview without a second command
    #[arg(long)]
    yes: bool,
}

#[derive(Serialize)]
struct DoctorReport {
    ok: bool,
    fts5: bool,
    database: PathBuf,
    database_status: String,
    roots: Vec<RootStatus>,
}

#[derive(Serialize)]
struct RootStatus {
    path: PathBuf,
    scope: String,
    exists: bool,
}

fn main() {
    let cli = Cli::parse();
    let hook = matches!(&cli.command, Command::Hook { .. });
    if let Err(error) = run(cli) {
        if hook {
            println!("{{}}");
            return;
        }
        eprintln!("skillpilot: {error:#}");
        std::process::exit(1);
    }
}

fn skill_directory(path: Option<&Path>) -> Result<PathBuf> {
    match path {
        Some(p) => Ok(p.to_owned()),
        None => Ok(skillpilot::user_home()
            .context("user home is not set")?
            .join(".agents/skills")),
    }
}

fn current_skills(cli: &Cli) -> Result<Vec<skillpilot::discovery::Skill>> {
    let cwd = cli
        .cwd
        .clone()
        .unwrap_or(std::env::current_dir()?)
        .canonicalize()?;
    let home = skillpilot::user_home();
    let roots = roots(&cwd, !cli.no_default_roots, &cli.root, home.as_deref())?;
    let report = discover(&roots)?;
    for warning in report.warnings {
        eprintln!("Warning: {warning}");
    }
    Ok(report.skills)
}

fn handle_manager(cli: &Cli) -> Result<bool> {
    match &cli.command {
        Command::Web {
            port,
            skills_dir,
            measurements,
        } => {
            let cwd = cli
                .cwd
                .clone()
                .unwrap_or(std::env::current_dir()?)
                .canonicalize()?;
            let home = skillpilot::user_home();
            let roots = roots(&cwd, !cli.no_default_roots, &cli.root, home.as_deref())?;
            let scope = scope_key(&cwd, !cli.no_default_roots, &cli.root, home.as_deref())?;
            let db = match cli
                .db
                .clone()
                .or_else(|| std::env::var_os("SKILLPILOT_DB").map(PathBuf::from))
            {
                Some(db) => db,
                None => default_database(home.as_deref())?,
            };
            let skills_dir = match skills_dir {
                Some(path) if path.is_absolute() => path.clone(),
                Some(path) => cwd.join(path),
                None => cwd.join(".agents/skills"),
            };
            web::serve(
                web::Config {
                    cwd,
                    skills_dir,
                    roots,
                    db,
                    scope,
                    measurements: measurements.clone(),
                },
                *port,
            )?;
        }
        Command::Ui { skills_dir } => ui::browse(&skill_directory(skills_dir.as_deref())?)?,
        Command::Profile {
            command: ProfileCommand::Export { preset, output },
        } => {
            profiles::export(preset, output)?;
            print_json(&serde_json::json!({"exported": output}))?;
        }
        Command::Profile {
            command:
                ProfileCommand::Apply {
                    file,
                    skills_dir,
                    yes,
                    approve,
                },
        } => {
            print_json(&profiles::apply(
                file,
                &skill_directory(skills_dir.as_deref())?,
                approve.as_deref(),
                *yes,
            )?)?;
        }
        Command::Dashboard {
            measurements,
            output,
        } => {
            dashboard::write(measurements.as_deref(), output)?;
            print_json(&serde_json::json!({"dashboard": output}))?;
        }
        Command::Marketplace {
            command: MarketplaceCommand::List { query },
        } => print_json(&marketplace::search(query)?)?,
        Command::Marketplace {
            command:
                MarketplaceCommand::Submit {
                    repository,
                    path,
                    reference,
                },
        } => {
            print_json(
                &serde_json::json!({"submission_url": marketplace::submission(repository, path, reference)?}),
            )?;
        }
        Command::Marketplace {
            command: MarketplaceCommand::Install(options),
        } => {
            let listing = marketplace::listing(&options.alias)?;
            print_json(&sources::manage(
                &listing.source,
                &skill_directory(options.skills_dir.as_deref())?,
                options.approve.as_deref(),
            )?)?;
        }
        Command::Skills {
            command: SkillsCommand::CheckBundles { selection },
        } => {
            print_json(&sources::check_bundles(Some(selection))?)?;
        }
        Command::Skills {
            command: SkillsCommand::Evaluate { cases },
        } => {
            let cwd = cli.cwd.clone().unwrap_or(std::env::current_dir()?);
            print_json(&manager::evaluate(cases, &cwd, &current_skills(cli)?)?)?;
        }
        Command::Skills {
            command: SkillsCommand::Detect,
        } => {
            print_json(&manager::detect(
                &cli.cwd.clone().unwrap_or(std::env::current_dir()?),
            )?)?;
        }
        Command::Skills {
            command: SkillsCommand::Recommend { prompt },
        } => {
            let cwd = cli.cwd.clone().unwrap_or(std::env::current_dir()?);
            print_json(&manager::recommend(
                &prompt.join(" "),
                &cwd,
                &current_skills(cli)?,
            )?)?;
        }
        Command::Skills {
            command: SkillsCommand::Doctor { relations },
        } => {
            let relations = adapters::load_relations(relations.as_deref())?;
            print_json(
                &serde_json::json!({"conflicts": manager::conflicts(&current_skills(cli)?, &relations)?,
                "note": "Declared conflicts and duplicate names are detected. Review semantic conflicts manually."}),
            )?;
        }
        Command::Sources {
            command: SourcesCommand::List { state_dir },
        } => {
            print_json(&sources::load(&sources::state_dir(state_dir.as_deref())?)?)?;
        }
        Command::Sources {
            command:
                SourcesCommand::Add {
                    alias,
                    repository,
                    path,
                    reference,
                    state_dir,
                    yes,
                },
        } => {
            let source = sources::Source {
                alias: alias.clone(),
                repository: repository.clone(),
                path: path.clone(),
                reference: reference.clone(),
            };
            sources::validate(&source)?;
            let dir = sources::state_dir(state_dir.as_deref())?;
            print_json(
                &serde_json::json!({"source": source, "settings": dir.join("sources.json"), "applied": yes}),
            )?;
            if *yes {
                sources::add(&dir, source)?;
            }
        }
        Command::Skills {
            command:
                SkillsCommand::Check(options)
                | SkillsCommand::Fetch(options)
                | SkillsCommand::Update(options),
        } => {
            let source = sources::get(
                &sources::state_dir(options.state_dir.as_deref())?,
                &options.alias,
            )?;
            let root = skill_directory(options.skills_dir.as_deref())?;
            let checking = matches!(
                &cli.command,
                Command::Skills {
                    command: SkillsCommand::Check(_)
                }
            );
            let updating = matches!(
                &cli.command,
                Command::Skills {
                    command: SkillsCommand::Update(_)
                }
            );
            anyhow::ensure!(!checking || options.approve.is_none(), "check is read-only");
            if updating && options.approve.is_some() {
                let preview = sources::manage(&source, &root, None)?;
                anyhow::ensure!(
                    preview.status == "update available",
                    "no managed update available"
                );
            }
            let report = sources::manage(&source, &root, options.approve.as_deref())?;
            print_json(&report)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn run(cli: Cli) -> Result<()> {
    if handle_manager(&cli)? {
        return Ok(());
    }
    if let Command::Demo { prompt } = &cli.command {
        let report = demo_route(prompt)?;
        if cli.json {
            return print_json(&report);
        }
        println!("Sample catalog · no setup required");
        if report.recommendations.is_empty() {
            println!("No skills recommended.");
        }
        for rec in &report.recommendations {
            println!("  {} — {}", rec.name, rec.reasons.join(", "));
        }
        println!("Try `pilotskill preview \"your task\"` with your own skills.");
        return Ok(());
    }
    if let Command::Preview { prompt } = &cli.command {
        let cwd = cli
            .cwd
            .clone()
            .unwrap_or(std::env::current_dir()?)
            .canonicalize()?;
        let home = skillpilot::user_home();
        let roots = roots(&cwd, !cli.no_default_roots, &cli.root, home.as_deref())?;
        let discovery = discover(&roots)?;
        for warning in &discovery.warnings {
            eprintln!("Warning: {warning}");
        }
        let task = if prompt.is_empty() {
            if std::io::stdin().is_terminal() && !cli.json {
                eprint!("Task > ");
                std::io::stderr().flush()?;
            }
            let mut line = String::new();
            std::io::stdin().lock().take(16_385).read_line(&mut line)?;
            anyhow::ensure!(
                line.len() <= 16_384 && !line.trim().is_empty(),
                "provide a task of at most 16384 bytes"
            );
            line
        } else {
            prompt.join(" ")
        };
        let report = routing::route(&task, &discovery.skills, &Default::default(), 8000, 3)?;
        return print_route(&report, cli.json);
    }
    if let Command::Benchmark { suite, iterations } = &cli.command {
        return print_json(&benchmark::run(*suite, *iterations as usize)?);
    }
    if matches!(
        &cli.command,
        Command::Skills {
            command: SkillsCommand::Packs
        }
    ) {
        let catalog = bundles::catalog()?;
        if cli.json {
            return print_json(&catalog);
        }
        let mut packs = std::collections::BTreeMap::<String, Vec<String>>::new();
        for skill in catalog {
            packs
                .entry(skill.pack)
                .or_default()
                .push(format!("{} ({})", skill.name, skill.license));
        }
        for (pack, skills) in packs {
            println!(
                "{pack} [{}]
  {}",
                skills.len(),
                skills.join(", ")
            );
        }
        println!("Use `pilotskill skills install <pack|skill|all>` to preview.");
        return Ok(());
    }
    if matches!(
        &cli.command,
        Command::Skills {
            command: SkillsCommand::Presets
        }
    ) {
        let presets = bundles::presets();
        if cli.json {
            return print_json(&presets);
        }
        for preset in presets {
            println!(
                "{} — {}\n  {}",
                preset.name,
                preset.description,
                preset.skills.join(", ")
            );
        }
        println!("Use `pilotskill skills install <preset>` to preview.");
        return Ok(());
    }
    if let Command::Skills {
        command: SkillsCommand::Install(options) | SkillsCommand::Uninstall(options),
    } = &cli.command
    {
        let action = if matches!(
            &cli.command,
            Command::Skills {
                command: SkillsCommand::Install(_)
            }
        ) {
            bundles::Action::Install
        } else {
            bundles::Action::Uninstall
        };
        let dir = match &options.skills_dir {
            Some(path) => path.clone(),
            None => {
                let base = if options.project {
                    cli.cwd.clone().unwrap_or(std::env::current_dir()?)
                } else {
                    skillpilot::user_home().context("user home is not set; use --skills-dir")?
                };
                let relative = match options.agent.unwrap_or(Agent::Codex) {
                    Agent::Codex => ".agents/skills",
                    Agent::Claude => ".claude/skills",
                };
                base.join(relative)
            }
        };
        let plan = bundles::plan(action, &options.selection, &dir)?;
        if options.yes {
            print_json(&plan)?;
            if let Some(approval) = plan.approval.as_deref() {
                bundles::execute(action, &options.selection, &dir, approval)?;
                eprintln!("Bundled skill operation completed.");
            }
        } else if let Some(approval) = &options.approve {
            bundles::execute(action, &options.selection, &dir, approval)?;
            eprintln!("Bundled skill operation completed.");
        } else {
            print_json(&plan)?;
        }
        return Ok(());
    }
    let management = match &cli.command {
        Command::Install(options) => Some((Action::Install, options)),
        Command::Update(options) => Some((Action::Update, options)),
        Command::Rollback(options) => Some((Action::Rollback, options)),
        Command::Uninstall(options) => Some((Action::Uninstall, options)),
        _ => None,
    };
    if let Some((action, options)) = management {
        let installer = Installer::new(
            &codex_home(options.codex_home.as_deref())?,
            &std::env::current_exe()?,
        )?;
        if let Some(approval) = &options.approve {
            installer.execute(action, approval)?;
            println!("Operation completed.");
        } else {
            print_json(&installer.preview(action)?)?;
        }
        return Ok(());
    }
    if let Command::Status { codex_home: home } = &cli.command {
        let installer = Installer::new(&codex_home(home.as_deref())?, &std::env::current_exe()?)?;
        return print_json(&installer.status()?);
    }
    let home = skillpilot::user_home();
    let db = match cli
        .db
        .clone()
        .or_else(|| std::env::var_os("SKILLPILOT_DB").map(PathBuf::from))
    {
        Some(path) => path,
        None => default_database(home.as_deref())?,
    };
    let adapter = |record, relations: Option<PathBuf>| AdapterConfig {
        db: db.clone(),
        cwd: cli.cwd.clone(),
        roots: cli.root.clone(),
        defaults: !cli.no_default_roots,
        home: home.clone(),
        record,
        relations,
    };
    match &cli.command {
        Command::Mcp { record, relations } => {
            return adapters::mcp::serve(adapter(*record, relations.clone()));
        }
        Command::Hook {
            record,
            relations,
            event,
        } => {
            let event = match event {
                HookCommand::UserPromptSubmit => Event::UserPromptSubmit,
                HookCommand::PostToolUse => Event::PostToolUse,
            };
            adapters::hooks::run(adapter(*record, relations.clone()), event);
            return Ok(());
        }
        _ => {}
    }
    let cwd = cli
        .cwd
        .unwrap_or(std::env::current_dir()?)
        .canonicalize()
        .context("resolve working directory")?;
    let roots = roots(&cwd, !cli.no_default_roots, &cli.root, home.as_deref())?;
    let scope = scope_key(&cwd, !cli.no_default_roots, &cli.root, home.as_deref())?;
    match cli.command {
        Command::Demo { .. } | Command::Preview { .. } => {
            unreachable!("handled before registry setup")
        }
        Command::Scan => {
            // Finish discovery before opening the database. A failed scan leaves the prior snapshot intact.
            let discovery = discover(&roots)?;
            let report = Registry::open(&db)?.update(&scope, discovery)?;
            if cli.json {
                print_json(&report)?;
            } else {
                println!(
                    "Scan complete: {} added, {} updated, {} removed, {} unchanged",
                    report.added, report.updated, report.removed, report.unchanged
                );
                for duplicate in report.duplicates {
                    println!("Duplicate name: {}", duplicate.name);
                    for path in duplicate.paths {
                        println!("  {}", path.display());
                    }
                }
                for warning in report.warnings {
                    eprintln!("Warning: {warning}");
                }
            }
        }
        Command::Search { query, limit } => {
            let hits =
                Registry::read_only(&db)?.search(&scope, &query.join(" "), limit as usize)?;
            if cli.json {
                print_json(&hits)?;
            } else if hits.is_empty() {
                println!("No matching skills.");
            } else {
                for hit in hits {
                    println!(
                        "{} [{}] {}\n  {}",
                        hit.name,
                        hit.scope,
                        hit.path.display(),
                        hit.description
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                }
            }
        }
        Command::Skills { command } => {
            let registry = Registry::read_only(&db)?;
            match command {
                SkillsCommand::Detect
                | SkillsCommand::CheckBundles { .. }
                | SkillsCommand::Evaluate { .. }
                | SkillsCommand::Recommend { .. }
                | SkillsCommand::Doctor { .. }
                | SkillsCommand::Check(_)
                | SkillsCommand::Fetch(_)
                | SkillsCommand::Update(_)
                | SkillsCommand::Packs
                | SkillsCommand::Presets
                | SkillsCommand::Install(_)
                | SkillsCommand::Uninstall(_) => {
                    unreachable!("bundle commands handled before registry access")
                }
                SkillsCommand::List => {
                    let skills = registry.list(&scope)?;
                    if cli.json {
                        print_json(&skills)?;
                    } else {
                        for skill in skills {
                            println!("{} [{}] {}", skill.name, skill.scope, skill.path.display());
                        }
                    }
                }
                SkillsCommand::Audit => {
                    let report = registry.audit(&scope)?;
                    if cli.json {
                        print_json(&report)?;
                    } else {
                        println!(
                            "Indexed: {}\nDuplicate names: {}\nScan warnings: {}\nStale paths: {}",
                            report.indexed,
                            report.duplicates.len(),
                            report.scan_warnings.len(),
                            report.stale_paths.len()
                        );
                        for duplicate in report.duplicates {
                            println!("Duplicate: {}", duplicate.name);
                            for path in duplicate.paths {
                                println!("  {}", path.display());
                            }
                        }
                        for warning in report.scan_warnings {
                            println!("Warning: {warning}");
                        }
                        for path in report.stale_paths {
                            println!("Stale: {}", path.display());
                        }
                    }
                }
            }
        }
        Command::Route {
            prompt,
            relations,
            budget,
            max_skills,
            project_tag,
        } => {
            let relations = adapters::load_relations(relations.as_deref())?;
            let skills = Registry::read_only(&db)?.list(&scope)?;
            let report = routing::route_with_context(
                &prompt.join(" "),
                &skills,
                &relations,
                budget as usize,
                max_skills as usize,
                &project_tag,
            )?;
            print_route(&report, cli.json)?;
        }
        Command::Stats => {
            let registry = Registry::read_only(&db)?;
            let report = serde_json::json!({"stats":registry.stats(&scope)?,"recent_runs":registry.recent_runs(&scope)?});
            print_json(&report)?;
        }
        Command::Feedback { run_id, rating } => {
            Registry::read_only(&db)?;
            Registry::open(&db)?.feedback(&scope, &run_id, &rating)?;
            if cli.json {
                print_json(&serde_json::json!({"recorded":true}))?;
            } else {
                println!("Feedback recorded.");
            }
        }
        Command::Evidence {
            command: EvidenceCommand::Clear { confirm },
        } => {
            anyhow::ensure!(confirm, "clear requires --confirm");
            Registry::read_only(&db)?;
            let count = Registry::open(&db)?.purge(&scope, None)?;
            if cli.json {
                print_json(&serde_json::json!({"removed_runs":count}))?;
            } else {
                println!("Removed {count} runs.");
            }
        }
        Command::Evidence {
            command:
                EvidenceCommand::Purge {
                    older_than_days,
                    confirm,
                },
        } => {
            anyhow::ensure!(confirm, "purge requires --confirm");
            Registry::read_only(&db)?;
            let count = Registry::open(&db)?.purge(&scope, Some(older_than_days))?;
            if cli.json {
                print_json(&serde_json::json!({"removed_runs":count}))?;
            } else {
                println!("Removed {count} runs.");
            }
        }
        Command::Sources { .. }
        | Command::Ui { .. }
        | Command::Web { .. }
        | Command::Profile { .. }
        | Command::Dashboard { .. }
        | Command::Marketplace { .. }
        | Command::Benchmark { .. }
        | Command::Mcp { .. }
        | Command::Hook { .. }
        | Command::Install(_)
        | Command::Update(_)
        | Command::Rollback(_)
        | Command::Uninstall(_)
        | Command::Status { .. } => {
            unreachable!("command handled before scope resolution")
        }
        Command::Doctor => {
            let fts5 = check_fts5().is_ok();
            let database_status = if !db.exists() {
                "not created yet".to_string()
            } else {
                match Registry::read_only(&db).and_then(|r| r.quick_check()) {
                    Ok(status) if status == "ok" => "healthy".into(),
                    Ok(status) => format!("check failed: {status}"),
                    Err(error) => format!("unavailable: {error:#}"),
                }
            };
            let ok = fts5 && (database_status == "healthy" || database_status == "not created yet");
            let report = DoctorReport {
                ok,
                fts5,
                database: db,
                database_status,
                roots: roots
                    .into_iter()
                    .map(|r| RootStatus {
                        exists: r.path.is_dir(),
                        path: r.path,
                        scope: r.scope,
                    })
                    .collect(),
            };
            if cli.json {
                print_json(&report)?;
            } else {
                println!(
                    "FTS5: {}\nDatabase: {} ({})",
                    if report.fts5 {
                        "available"
                    } else {
                        "unavailable"
                    },
                    report.database.display(),
                    report.database_status
                );
                for root in &report.roots {
                    println!(
                        "Root [{}] {} {}",
                        root.scope,
                        root.path.display(),
                        if root.exists { "present" } else { "missing" }
                    );
                }
            }
            if !ok {
                anyhow::bail!("diagnostics found a problem");
            }
        }
    }
    Ok(())
}

fn codex_home(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return Ok(path.to_owned());
    }
    if let Some(path) = std::env::var_os("CODEX_HOME") {
        return Ok(path.into());
    }
    Ok(skillpilot::user_home()
        .context("set CODEX_HOME or user home")?
        .join(".codex"))
}

fn default_database(home: Option<&Path>) -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        Ok(home
            .context("HOME is required for the default database")?
            .join("Library/Application Support/SkillPilot/registry.sqlite3"))
    }
    #[cfg(windows)]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| home.map(|h| h.join("AppData/Local")))
            .context("LOCALAPPDATA or user home is required for the default database")?;
        Ok(base.join("PilotSkill/registry.sqlite3"))
    }
    #[cfg(all(not(target_os = "macos"), not(windows)))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.map(|h| h.join(".local/share")))
            .context("set SKILLPILOT_DB or HOME")?;
        Ok(base.join("skillpilot/registry.sqlite3"))
    }
}

fn print_json(value: &impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn demo_route(prompt: &str) -> Result<routing::Route> {
    let temp = tempfile::tempdir()?;
    for (name, description) in [
        ("diagnosing-bugs", "Investigate bugs and their causes"),
        ("tdd", "Develop with regression tests"),
        ("copywriting", "Write marketing copy"),
    ] {
        let dir = temp.path().join(name);
        std::fs::create_dir(&dir)?;
        std::fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {description}\n---\nSample instructions.\n"),
        )?;
    }
    let mut discovery = discover(&[skillpilot::discovery::Root {
        path: temp.path().into(),
        scope: "sample".into(),
        explicit: true,
    }])?;
    for skill in &mut discovery.skills {
        skill.id = skillpilot::discovery::hash(skill.name.as_bytes());
    }
    routing::route(prompt, &discovery.skills, &Default::default(), 8000, 3)
}

fn print_route(report: &routing::Route, json: bool) -> Result<()> {
    if json {
        return print_json(report);
    }
    if report.recommendations.is_empty() {
        println!("No skills recommended.");
    }
    for rec in &report.recommendations {
        println!(
            "{} [{}] {} (~{} tokens)\n  {}",
            rec.name,
            rec.scope,
            rec.path.display(),
            rec.estimated_tokens,
            rec.reasons.join(", ")
        );
    }
    for exclusion in &report.exclusions {
        println!("Skipped {}: {}", exclusion.name, exclusion.reason);
    }
    for hint in &report.tool_hints {
        println!("Tool hint: {hint}");
    }
    println!(
        "Estimated context: {}/{} tokens",
        report.estimated_tokens, report.token_budget
    );
    Ok(())
}

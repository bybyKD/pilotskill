//! Explicit, preview-first management of SkillPilot-owned Codex entries.
mod config;
mod files;
mod transaction;

use crate::discovery::hash;
use anyhow::{Context, Result, ensure};
use config::Operation;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const STATE: &str = "skillpilot/state.json";
const PENDING: &str = "skillpilot/pending.json";
const CONFIG: &str = "config.toml";
const HOOKS: &str = "hooks.json";
const AGENTS: &str = "AGENTS.md";

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Install,
    Update,
    Rollback,
    Uninstall,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: String,
    binary_hash: String,
    binary_rel: String,
    created_config: bool,
    created_hooks: bool,
    created_agents: bool,
    created_servers: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    active: Option<Record>,
    last_transaction: String,
}

#[derive(Clone, PartialEq, Eq)]
struct Snapshot {
    data: Option<Vec<u8>>,
    mode: Option<u32>,
}

impl Snapshot {
    fn missing() -> Self {
        Self {
            data: None,
            mode: None,
        }
    }
    fn new(data: Vec<u8>, mode: u32) -> Self {
        Self {
            data: Some(data),
            mode: Some(mode),
        }
    }
    fn digest(&self) -> Option<String> {
        self.data.as_deref().map(hash)
    }
    fn text(&self) -> Result<&str> {
        self.data
            .as_deref()
            .map(files::text)
            .transpose()
            .map(|s| s.unwrap_or(""))
    }
}

fn snapshot(root: &Path, path: &str) -> Result<Snapshot> {
    Ok(Snapshot {
        data: files::read(root, path)?,
        mode: files::mode(root, path)?,
    })
}

struct Change {
    path: String,
    before: Snapshot,
    after: Snapshot,
}

struct Plan {
    action: Action,
    changes: Vec<Change>,
    state_before: Snapshot,
    // Normal actions create a new state with the transaction ID at apply time.
    next_active: Option<Record>,
    write_state: bool,
    pending_before: Option<String>,
    pending_after: Option<String>,
    notes: Vec<String>,
}

#[derive(Serialize)]
pub struct Preview {
    pub action: Action,
    pub codex_home: PathBuf,
    pub approval: Option<String>,
    pub changes: Vec<ChangeSummary>,
    pub notes: Vec<String>,
}

#[derive(Serialize)]
pub struct ChangeSummary {
    pub path: PathBuf,
    pub before_sha256: Option<String>,
    pub after_sha256: Option<String>,
    pub before_mode: Option<u32>,
    pub after_mode: Option<u32>,
    pub before_owned: Option<String>,
    pub after_owned: Option<String>,
    pub generated_on_apply: bool,
}

pub struct Installer {
    root: PathBuf,
    source: PathBuf,
}

impl Installer {
    pub fn new(home: &Path, source: &Path) -> Result<Self> {
        ensure!(
            cfg!(unix),
            "installation is currently supported on macOS and Linux"
        );
        Ok(Self {
            root: files::root_path(home)?,
            source: source.canonicalize().context("resolve source binary")?,
        })
    }

    pub fn preview(&self, action: Action) -> Result<Preview> {
        let plan = self.plan(action)?;
        self.describe(&plan)
    }

    pub fn execute(&self, action: Action, approval: &str) -> Result<()> {
        let plan = self.plan(action)?;
        let expected = self.fingerprint(&plan)?;
        ensure!(
            !plan.changes.is_empty() || plan.write_state || plan.pending_before.is_some(),
            "nothing to apply"
        );
        ensure!(
            approval == expected,
            "approval does not match the current preview"
        );
        // The lock is created only after an exact preview has been approved.
        let _lock = transaction::lock(&self.root)?;
        let plan = self.plan(action)?;
        ensure!(
            approval == self.fingerprint(&plan)?,
            "configuration changed after preview; review a new preview"
        );
        transaction::apply(&self.root, plan, approval)
    }

    pub fn status(&self) -> Result<serde_json::Value> {
        let pending = self.pending()?;
        let state = self.state()?;
        let active = state.as_ref().and_then(|s| s.active.as_ref());
        let health = match active {
            Some(record) => match self.verify(record) {
                Ok(()) => "healthy".to_string(),
                Err(e) => format!("drift: {e}"),
            },
            None => "not installed".to_string(),
        };
        Ok(
            serde_json::json!({"codex_home":self.root,"installed":active.is_some(),"version":active.map(|r| &r.version),
            "binary":active.map(|r| self.root.join(&r.binary_rel)),"health":health,"recovery_pending":pending.is_some()}),
        )
    }

    fn state(&self) -> Result<Option<State>> {
        let Some(bytes) = files::read(&self.root, STATE)? else {
            return Ok(None);
        };
        let state: State =
            serde_json::from_str(files::text(&bytes)?).context("invalid SkillPilot state")?;
        ensure!(hex_id(&state.last_transaction), "invalid transaction ID");
        if let Some(record) = &state.active {
            validate_record(record)?;
        }
        Ok(Some(state))
    }

    fn pending(&self) -> Result<Option<String>> {
        let Some(bytes) = files::read(&self.root, PENDING)? else {
            return Ok(None);
        };
        let id: String =
            serde_json::from_str(files::text(&bytes)?).context("invalid pending transaction")?;
        ensure!(hex_id(&id), "invalid pending transaction ID");
        Ok(Some(id))
    }

    fn verify(&self, record: &Record) -> Result<()> {
        validate_record(record)?;
        let binary = self.root.join(&record.binary_rel);
        let data =
            files::read(&self.root, &record.binary_rel)?.context("managed binary is missing")?;
        ensure!(
            hash(&data) == record.binary_hash,
            "managed binary was changed"
        );
        let binary = binary.to_str().context("non-UTF-8 binary path")?;
        let cfg = files::read(&self.root, CONFIG)?.context("config.toml is missing")?;
        config::config(files::text(&cfg)?, binary, Operation::Remove)?;
        let hooks = files::read(&self.root, HOOKS)?.context("hooks.json is missing")?;
        config::hooks(Some(files::text(&hooks)?), binary, None, Operation::Remove)?;
        let agents = files::read(&self.root, AGENTS)?.context("AGENTS.md is missing")?;
        config::agents(files::text(&agents)?, false)?;
        Ok(())
    }

    fn plan(&self, action: Action) -> Result<Plan> {
        let pending = self.pending()?;
        if action == Action::Rollback {
            let id = match pending.as_ref() {
                Some(id) => id.clone(),
                None => {
                    self.state()?
                        .context("no installation history")?
                        .last_transaction
                }
            };
            let (changes, pending_after) =
                transaction::reverse(&self.root, &id, pending.is_some())?;
            return Ok(Plan {
                action,
                changes,
                state_before: snapshot(&self.root, STATE)?,
                next_active: None,
                write_state: false,
                pending_before: pending.clone(),
                pending_after,
                notes: vec![if pending.is_some() {
                    "Recover an interrupted transaction".into()
                } else {
                    "Restore the previous transaction".into()
                }],
            });
        }
        ensure!(
            pending.is_none(),
            "an interrupted transaction requires rollback first"
        );
        let state_before = snapshot(&self.root, STATE)?;
        let state = self.state()?;
        let active = state.as_ref().and_then(|s| s.active.as_ref());
        let mut plan = Plan {
            action,
            changes: Vec::new(),
            state_before,
            next_active: None,
            write_state: false,
            pending_before: None,
            pending_after: None,
            notes: Vec::new(),
        };
        match (action, active) {
            (Action::Install, Some(record)) => {
                self.verify(record)?;
                plan.notes
                    .push("Already installed. Use update to replace the binary.".into());
            }
            (Action::Update | Action::Uninstall, None) => {
                anyhow::bail!("SkillPilot is not installed")
            }
            (Action::Install, None) => {
                let cfg = snapshot(&self.root, CONFIG)?;
                let hooks = snapshot(&self.root, HOOKS)?;
                let agents = snapshot(&self.root, AGENTS)?;
                let doc = cfg
                    .text()?
                    .parse::<toml_edit::DocumentMut>()
                    .map_err(|_| anyhow::anyhow!("invalid config.toml"))?;
                ensure!(
                    !doc.get("hooks")
                        .is_some_and(|v| v.to_string().to_ascii_lowercase().contains("skillpilot")),
                    "an inline SkillPilot hook may already exist in config.toml"
                );
                let (binary, binary_hash, binary_rel) = self.source_binary()?;
                let record = Record {
                    version: env!("CARGO_PKG_VERSION").into(),
                    binary_hash,
                    binary_rel: binary_rel.clone(),
                    created_config: cfg.data.is_none(),
                    created_hooks: hooks.data.is_none(),
                    created_agents: agents.data.is_none(),
                    created_servers: !doc.contains_key("mcp_servers"),
                };
                let path = self.root.join(&binary_rel);
                let path = path.to_str().context("non-UTF-8 binary path")?;
                ensure!(
                    snapshot(&self.root, &binary_rel)?.data.is_none(),
                    "binary destination already exists"
                );
                let cfg_after = config::config(cfg.text()?, path, Operation::Add)?;
                let hooks_after = config::hooks(
                    hooks.data.as_deref().map(files::text).transpose()?,
                    path,
                    None,
                    Operation::Add,
                )?;
                let agents_after = config::agents(agents.text()?, true)?;
                plan.changes.push(Change {
                    path: binary_rel,
                    before: Snapshot::missing(),
                    after: Snapshot::new(binary, 0o700),
                });
                add_text(&mut plan, CONFIG, cfg, Some(cfg_after))?;
                add_text(&mut plan, HOOKS, hooks, Some(hooks_after))?;
                add_text(&mut plan, AGENTS, agents, Some(agents_after))?;
                plan.next_active = Some(record);
                plan.write_state = true;
                plan.notes.push("Add MCP server, prompt hook and bounded instruction block. Codex still requires hook trust.".into());
                if self.root.join("AGENTS.override.md").exists() {
                    plan.notes.push("AGENTS.override.md may take precedence over the new instruction block. It will remain unchanged.".into());
                }
            }
            (Action::Update, Some(record)) => {
                self.verify(record)?;
                let (binary, binary_hash, binary_rel) = self.source_binary()?;
                if binary_hash == record.binary_hash {
                    plan.notes
                        .push("Installed binary already matches this executable.".into());
                } else {
                    let old = self.root.join(&record.binary_rel);
                    let new = self.root.join(&binary_rel);
                    let old = old.to_str().context("non-UTF-8 binary path")?;
                    let new = new.to_str().context("non-UTF-8 binary path")?;
                    ensure!(
                        snapshot(&self.root, &binary_rel)?.data.is_none(),
                        "binary destination already exists"
                    );
                    let cfg = snapshot(&self.root, CONFIG)?;
                    let hooks = snapshot(&self.root, HOOKS)?;
                    let cfg_after = config::replace_server(cfg.text()?, old, new)?;
                    let hooks_after =
                        config::hooks(Some(hooks.text()?), old, Some(new), Operation::Replace)?;
                    plan.changes.push(Change {
                        path: binary_rel.clone(),
                        before: Snapshot::missing(),
                        after: Snapshot::new(binary, 0o700),
                    });
                    add_text(&mut plan, CONFIG, cfg, Some(cfg_after))?;
                    add_text(&mut plan, HOOKS, hooks, Some(hooks_after))?;
                    plan.changes.push(Change {
                        path: record.binary_rel.clone(),
                        before: snapshot(&self.root, &record.binary_rel)?,
                        after: Snapshot::missing(),
                    });
                    let mut next = record.clone();
                    next.binary_hash = binary_hash;
                    next.binary_rel = binary_rel;
                    next.version = env!("CARGO_PKG_VERSION").into();
                    plan.next_active = Some(next);
                    plan.write_state = true;
                    plan.notes.push("Replace the managed binary and its MCP and hook references. Review hook trust again in Codex.".into());
                }
            }
            (Action::Uninstall, Some(record)) => {
                self.verify(record)?;
                let binary = self.root.join(&record.binary_rel);
                let binary = binary.to_str().context("non-UTF-8 binary path")?;
                let cfg = snapshot(&self.root, CONFIG)?;
                let hooks = snapshot(&self.root, HOOKS)?;
                let agents = snapshot(&self.root, AGENTS)?;
                let mut cfg_after = config::config(cfg.text()?, binary, Operation::Remove)?;
                if record.created_servers {
                    let mut doc = cfg_after.parse::<toml_edit::DocumentMut>()?;
                    if doc
                        .get("mcp_servers")
                        .and_then(|v| v.as_table())
                        .is_some_and(|t| t.is_empty())
                    {
                        doc.remove("mcp_servers");
                        cfg_after = doc.to_string();
                    }
                }
                let hooks_after =
                    config::hooks(Some(hooks.text()?), binary, None, Operation::Remove)?;
                let agents_after = config::agents(agents.text()?, false)?;
                let cfg_after = if record.created_config && cfg_after.trim().is_empty() {
                    None
                } else {
                    Some(cfg_after)
                };
                let hooks_after = if record.created_hooks
                    && serde_json::from_str::<serde_json::Value>(&hooks_after)?
                        .as_object()
                        .is_some_and(|o| o.is_empty())
                {
                    None
                } else {
                    Some(hooks_after)
                };
                let agents_after = if record.created_agents && agents_after.is_empty() {
                    None
                } else {
                    Some(agents_after)
                };
                add_text(&mut plan, CONFIG, cfg, cfg_after)?;
                add_text(&mut plan, HOOKS, hooks, hooks_after)?;
                add_text(&mut plan, AGENTS, agents, agents_after)?;
                plan.changes.push(Change {
                    path: record.binary_rel.clone(),
                    before: snapshot(&self.root, &record.binary_rel)?,
                    after: Snapshot::missing(),
                });
                plan.write_state = true;
                plan.notes.push("Remove only the verified SkillPilot entries and managed binary. Backups remain.".into());
            }
            _ => unreachable!(),
        }
        Ok(plan)
    }

    fn source_binary(&self) -> Result<(Vec<u8>, String, String)> {
        let bytes = files::read_file(&self.source)?.context("source binary missing")?;
        let digest = hash(&bytes);
        let relative = format!("skillpilot/bin/skillpilot-{digest}");
        Ok((bytes, digest, relative))
    }

    fn fingerprint(&self, plan: &Plan) -> Result<String> {
        let changes: Vec<_> = plan
            .changes
            .iter()
            .map(|c| {
                (
                    &c.path,
                    c.before.digest(),
                    c.before.mode,
                    c.after.digest(),
                    c.after.mode,
                )
            })
            .collect();
        let data = serde_json::to_vec(&(
            plan.action,
            &self.root,
            changes,
            plan.state_before.digest(),
            plan.state_before.mode,
            &plan.next_active,
            plan.write_state,
            &plan.pending_before,
            &plan.pending_after,
            &plan.notes,
        ))?;
        Ok(hash(&data))
    }

    fn preview_binaries(&self, plan: &Plan) -> Result<Vec<String>> {
        let mut paths = Vec::new();
        for change in &plan.changes {
            if change.path.starts_with("skillpilot/bin/") {
                paths.push(self.root.join(&change.path));
            }
            if change.path == CONFIG {
                for snapshot in [&change.before, &change.after] {
                    if let Ok(text) = snapshot.text()
                        && let Ok(doc) = text.parse::<toml_edit::DocumentMut>()
                        && let Some(command) = doc
                            .get("mcp_servers")
                            .and_then(|v| v.get("skillpilot"))
                            .and_then(|v| v.get("command"))
                            .and_then(|v| v.as_str())
                    {
                        let path = PathBuf::from(command);
                        if let Ok(relative) = path.strip_prefix(&self.root)
                            && relative.to_str().is_some_and(managed_path)
                            && command.contains("/skillpilot/bin/")
                        {
                            paths.push(path);
                        }
                    }
                }
            }
        }
        if let Some(record) = &plan.next_active {
            paths.push(self.root.join(&record.binary_rel));
        }
        paths.sort();
        paths.dedup();
        Ok(paths
            .into_iter()
            .filter_map(|p| p.to_str().map(str::to_owned))
            .collect())
    }

    // Project only SkillPilot-owned values into the preview. Never print unrelated configuration.
    fn owned_view(&self, path: &str, snapshot: &Snapshot, binaries: &[String]) -> Option<String> {
        let text = snapshot.text().ok()?;
        if path == CONFIG {
            return binaries.iter().find(|binary| config::config(text, binary, Operation::Remove).is_ok())
                .map(|binary| serde_json::json!({"mcp_servers":{"skillpilot":{"command":binary,"args":["mcp"]}}}).to_string());
        }
        if path == HOOKS {
            let doc: serde_json::Value = serde_json::from_str(text).ok()?;
            return binaries
                .iter()
                .map(|binary| config::hook_group(binary))
                .find(|group| {
                    doc.get("hooks")
                        .and_then(|v| v.get("UserPromptSubmit"))
                        .and_then(|v| v.as_array())
                        .is_some_and(|groups| groups.contains(group))
                })
                .map(|group| {
                    serde_json::json!({"hooks":{"UserPromptSubmit":[group]}}).to_string()
                });
        }
        if path == AGENTS && text.contains(config::BLOCK) {
            return Some(config::BLOCK.into());
        }
        None
    }

    fn describe(&self, plan: &Plan) -> Result<Preview> {
        let binaries = self.preview_binaries(plan)?;
        let mut changes: Vec<_> = plan
            .changes
            .iter()
            .map(|c| ChangeSummary {
                path: self.root.join(&c.path),
                before_sha256: c.before.digest(),
                after_sha256: c.after.digest(),
                before_mode: c.before.mode,
                after_mode: c.after.mode,
                before_owned: self.owned_view(&c.path, &c.before, &binaries),
                after_owned: self.owned_view(&c.path, &c.after, &binaries),
                generated_on_apply: false,
            })
            .collect();
        if plan.write_state {
            changes.push(ChangeSummary {
                path: self.root.join(STATE),
                before_sha256: plan.state_before.digest(),
                after_sha256: None,
                before_mode: plan.state_before.mode,
                after_mode: Some(0o600),
                before_owned: None,
                after_owned: None,
                generated_on_apply: true,
            });
        }
        let approval = if changes.is_empty() && plan.pending_before.is_none() {
            None
        } else {
            Some(self.fingerprint(plan)?)
        };
        let mut notes = plan.notes.clone();
        if approval.is_some() {
            notes.push("Atomic replacement preserves Unix permission bits. Extended attributes, ACLs and ownership are not copied.".into());
        }
        Ok(Preview {
            action: plan.action,
            codex_home: self.root.clone(),
            approval,
            changes,
            notes,
        })
    }
}

fn add_text(plan: &mut Plan, path: &str, before: Snapshot, after: Option<String>) -> Result<()> {
    let after = match after {
        Some(text) => Snapshot::new(text.into_bytes(), before.mode.unwrap_or(0o600)),
        None => Snapshot::missing(),
    };
    if before != after {
        plan.changes.push(Change {
            path: path.into(),
            before,
            after,
        });
    }
    Ok(())
}

fn hex_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn validate_record(record: &Record) -> Result<()> {
    ensure!(
        hex_id(&record.binary_hash)
            && record.binary_rel == format!("skillpilot/bin/skillpilot-{}", record.binary_hash),
        "invalid managed binary record"
    );
    ensure!(
        !record.version.is_empty() && record.version.len() <= 64,
        "invalid version"
    );
    Ok(())
}

fn managed_path(path: &str) -> bool {
    matches!(path, CONFIG | HOOKS | AGENTS | STATE)
        || path
            .strip_prefix("skillpilot/bin/skillpilot-")
            .is_some_and(hex_id)
}

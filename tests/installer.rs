#![cfg(unix)]

use skillpilot::installer::{Action, Installer};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

struct Fixture {
    temp: TempDir,
}
impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("codex");
        fs::create_dir(&home).unwrap();
        fs::write(
            home.join("config.toml"),
            "[mcp_servers.other]\ncommand = \"other\"\n[other]\nsecret = \"DO_NOT_SHOW\"\n",
        )
        .unwrap();
        fs::write(home.join("hooks.json"), r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"rtk hook"}]}],"UserPromptSubmit":[{"hooks":[{"type":"command","command":"existing hook"}]}]}}"#).unwrap();
        fs::write(home.join("AGENTS.md"), "Existing instructions\n").unwrap();
        fs::write(temp.path().join("source"), b"version one").unwrap();
        Self { temp }
    }
    fn home(&self) -> std::path::PathBuf {
        self.temp.path().join("codex")
    }
    fn installer(&self) -> Installer {
        Installer::new(&self.home(), &self.temp.path().join("source")).unwrap()
    }
    fn apply(&self, action: Action) {
        let installer = self.installer();
        let preview = installer.preview(action).unwrap();
        installer
            .execute(action, preview.approval.as_deref().unwrap())
            .unwrap();
    }
}
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn preview_is_read_only_redacted_and_requires_current_approval() {
    let fixture = Fixture::new();
    let installer = fixture.installer();
    let preview = installer.preview(Action::Install).unwrap();
    let display = serde_json::to_string(&preview).unwrap();
    assert!(!display.contains("DO_NOT_SHOW"));
    assert!(display.contains("mcp_servers") && display.contains("UserPromptSubmit"));
    assert!(!fixture.home().join("skillpilot").exists());
    assert!(installer.execute(Action::Install, "wrong").is_err());
    assert!(!fixture.home().join("skillpilot").exists());
    fs::write(fixture.home().join("AGENTS.md"), "Changed after preview\n").unwrap();
    assert!(
        installer
            .execute(Action::Install, preview.approval.as_deref().unwrap())
            .is_err()
    );
    assert!(!fixture.home().join("skillpilot").exists());
}

#[test]
fn install_update_uninstall_and_rollback_preserve_other_settings() {
    let fixture = Fixture::new();
    let original_config = read(&fixture.home().join("config.toml"));
    let original_hooks = read(&fixture.home().join("hooks.json"));
    let original_agents = read(&fixture.home().join("AGENTS.md"));
    fixture.apply(Action::Install);
    assert_eq!(fixture.installer().status().unwrap()["health"], "healthy");
    assert!(
        fixture
            .installer()
            .preview(Action::Install)
            .unwrap()
            .approval
            .is_none()
    );
    assert!(
        fixture
            .installer()
            .preview(Action::Update)
            .unwrap()
            .approval
            .is_none()
    );
    let hooks: serde_json::Value =
        serde_json::from_str(&read(&fixture.home().join("hooks.json"))).unwrap();
    assert_eq!(
        hooks["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "rtk hook"
    );
    assert_eq!(
        hooks["hooks"]["UserPromptSubmit"].as_array().unwrap().len(),
        2
    );
    fs::write(fixture.temp.path().join("source"), b"version two").unwrap();
    fixture.apply(Action::Update);
    assert_eq!(fixture.installer().status().unwrap()["health"], "healthy");
    fixture.apply(Action::Rollback);
    assert_eq!(fixture.installer().status().unwrap()["health"], "healthy");
    // Unrelated edits are preserved when uninstalling.
    let cfg = fixture.home().join("config.toml");
    fs::write(&cfg, read(&cfg) + "\n[extra]\nvalue = 42\n").unwrap();
    let agents = fixture.home().join("AGENTS.md");
    fs::write(&agents, read(&agents) + "Later instruction\n").unwrap();
    fixture.apply(Action::Uninstall);
    assert_eq!(fixture.installer().status().unwrap()["installed"], false);
    assert!(read(&cfg).contains("[extra]"));
    assert!(read(&cfg).contains("DO_NOT_SHOW"));
    assert!(read(&agents).contains("Later instruction"));
    assert!(!read(&agents).contains("skillpilot:start"));
    assert!(read(&fixture.home().join("hooks.json")).contains("rtk hook"));
    fixture.apply(Action::Rollback);
    assert_eq!(fixture.installer().status().unwrap()["health"], "healthy");
    // Rollback of uninstall restores the exact pre-uninstall bytes, including later edits.
    assert!(read(&cfg).contains("[extra]"));
    assert_ne!(read(&cfg), original_config);
    assert_ne!(read(&fixture.home().join("hooks.json")), original_hooks);
    assert_ne!(read(&agents), original_agents);
}

#[test]
fn rollback_refuses_drift_and_uninstall_refuses_edited_owned_entries() {
    let fixture = Fixture::new();
    fixture.apply(Action::Install);
    let agents = fixture.home().join("AGENTS.md");
    fs::write(&agents, read(&agents) + "Unrelated edit\n").unwrap();
    assert!(fixture.installer().preview(Action::Rollback).is_err());
    assert!(fixture.installer().preview(Action::Uninstall).is_ok());
    fs::write(
        &agents,
        read(&agents).replace("Consider SkillPilot", "Always use SkillPilot"),
    )
    .unwrap();
    assert!(fixture.installer().preview(Action::Uninstall).is_err());
    assert!(read(&agents).contains("Always use SkillPilot"));
}

#[test]
fn conflicting_entries_are_never_overwritten() {
    let fixture = Fixture::new();
    let cfg = fixture.home().join("config.toml");
    fs::write(
        &cfg,
        "[mcp_servers.skillpilot]\ncommand = \"someone-else\"\n",
    )
    .unwrap();
    assert!(fixture.installer().preview(Action::Install).is_err());
    assert!(!fixture.home().join("skillpilot").exists());
    assert!(read(&cfg).contains("someone-else"));
}

#[cfg(unix)]
#[test]
fn symlinked_files_are_rejected() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let outside = fixture.temp.path().join("outside");
    fs::write(&outside, "private").unwrap();
    fs::remove_file(fixture.home().join("AGENTS.md")).unwrap();
    symlink(&outside, fixture.home().join("AGENTS.md")).unwrap();
    assert!(fixture.installer().preview(Action::Install).is_err());
    assert_eq!(read(&outside), "private");
}

#[test]
fn corrupted_backup_blocks_rollback() {
    let fixture = Fixture::new();
    fixture.apply(Action::Install);
    let state: serde_json::Value =
        serde_json::from_str(&read(&fixture.home().join("skillpilot/state.json"))).unwrap();
    let id = state["last_transaction"].as_str().unwrap();
    let backup = fixture
        .home()
        .join(format!("skillpilot/transactions/{id}/before-1.bin"));
    fs::write(backup, b"corrupted").unwrap();
    assert!(fixture.installer().preview(Action::Rollback).is_err());
    assert_eq!(fixture.installer().status().unwrap()["health"], "healthy");
}

#[test]
fn concurrent_installer_is_rejected() {
    let fixture = Fixture::new();
    let installer = fixture.installer();
    let preview = installer.preview(Action::Install).unwrap();
    let dir = fixture.home().join("skillpilot");
    fs::create_dir(&dir).unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("lock"))
        .unwrap();
    lock.lock().unwrap();
    assert!(
        installer
            .execute(Action::Install, preview.approval.as_deref().unwrap())
            .is_err()
    );
    assert!(!fixture.home().join("skillpilot/state.json").exists());
    drop(lock);
}

#[cfg(unix)]
#[test]
fn writable_by_others_home_is_rejected() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    fs::set_permissions(fixture.home(), fs::Permissions::from_mode(0o777)).unwrap();
    let installer = fixture.installer();
    let preview = installer.preview(Action::Install).unwrap();
    assert!(
        installer
            .execute(Action::Install, preview.approval.as_deref().unwrap())
            .is_err()
    );
    assert!(!fixture.home().join("skillpilot").exists());
}

#[test]
fn duplicate_json_keys_are_rejected_without_writes() {
    let fixture = Fixture::new();
    fs::write(
        fixture.home().join("hooks.json"),
        r#"{"hooks":{},"hooks":{"PreToolUse":[]}}"#,
    )
    .unwrap();
    assert!(fixture.installer().preview(Action::Install).is_err());
    assert!(!fixture.home().join("skillpilot").exists());
}

#[test]
fn malformed_config_errors_do_not_expose_secrets() {
    let fixture = Fixture::new();
    fs::write(fixture.home().join("config.toml"), "SECRET_MARKER = [\n").unwrap();
    let error = match fixture.installer().preview(Action::Install) {
        Ok(_) => panic!("invalid TOML was accepted"),
        Err(error) => format!("{error:#}"),
    };
    assert!(!error.contains("SECRET_MARKER"));
}

#[test]
fn unrelated_json_numbers_keep_their_precision() {
    let fixture = Fixture::new();
    let hooks = fixture.home().join("hooks.json");
    fs::write(
        &hooks,
        r#"{"other":123456789012345678901234567890,"hooks":{}}"#,
    )
    .unwrap();
    fixture.apply(Action::Install);
    assert!(read(&hooks).contains("123456789012345678901234567890"));
    fixture.apply(Action::Uninstall);
    assert!(read(&hooks).contains("123456789012345678901234567890"));
}

#[cfg(unix)]
#[test]
fn hard_linked_configuration_is_rejected() {
    let fixture = Fixture::new();
    let config = fixture.home().join("config.toml");
    fs::hard_link(&config, fixture.temp.path().join("linked-config")).unwrap();
    assert!(fixture.installer().preview(Action::Install).is_err());
    assert!(!fixture.home().join("skillpilot").exists());
}

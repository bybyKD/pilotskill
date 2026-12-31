# Installation and rollback

The installer supports macOS and Linux. It manages the PilotSkill MCP entry, one prompt hook, a bounded global instruction block and a local copy of the executable. No installation has been applied to the owner's Codex home during development.

## Bundled skills

Bundled skills are independent of the Codex integration installer. Run `pilotskill skills packs` to list them and `pilotskill skills install essential` to preview the destination. Add `--yes` to install, or use `--approve HASH` with the reviewed preview hash. The default destination is `~/.agents/skills`. Use `--skills-dir PATH` to override it. See the [catalog and licenses](../bundles/README.md). Existing or modified skills are skipped. Run `pilotskill scan` after installation.

## Preview and approval

Build the binary you intend to install. Running the binary from a release build avoids copying a debug build.

```sh
cargo build --release --locked
./target/release/pilotskill install
```

The default Codex home is `CODEX_HOME` or `~/.codex`. Use `--codex-home /absolute/path` to target a disposable profile. Preview is read-only. It shows the resolved paths, before and after hashes and permissions, and the owned portions of configuration. Unrelated settings and secrets are omitted. The state file is generated during apply.

Review the preview and its `approval` hash. Only an explicit invocation with the matching hash applies the plan.

```sh
./target/release/pilotskill install --approve HASH_FROM_REVIEWED_PREVIEW
./target/release/pilotskill status
```

If any relevant file changes, request a new preview. A repeated installation with the same owned entries is a no-op. The installer does not trust hooks on your behalf. Review the new hook in Codex with `/hooks` and restart the session when needed.

## What changes

- `config.toml` receives `mcp_servers.skillpilot` pointing at the managed binary.
- `hooks.json` receives a `UserPromptSubmit` command group. Existing groups, including RTK, are preserved.
- `AGENTS.md` receives a marked instruction block using the compatibility name SkillPilot. An existing `AGENTS.override.md` may take precedence and is left untouched.
- `skillpilot/bin/skillpilot-HASH` contains the local executable. State, lock and transaction backups live under `skillpilot/` in the Codex home.

For compatibility with existing installations, managed settings and storage retain the `skillpilot` identifier. The public command is `pilotskill`.

The installer leaves recording off and does not install a PostToolUse hook. Hooks use the last scanned scope. Scan each project working directory before expecting advice. MCP uses the server's startup working directory. No network download, skill installation or hook trust change occurs.

## Update

Build the new executable locally, then run its `update` command. Preview and approve the new hash. The update replaces the owned binary and references. A matching binary is a no-op. Review the changed hook in Codex again.

```sh
./target/release/pilotskill update
./target/release/pilotskill update --approve HASH_FROM_REVIEWED_PREVIEW
```

## Rollback and uninstall

```sh
pilotskill rollback
pilotskill rollback --approve HASH_FROM_REVIEWED_PREVIEW
pilotskill uninstall
pilotskill uninstall --approve HASH_FROM_REVIEWED_PREVIEW
```

Rollback restores the previous transaction's exact file contents and permissions. It refuses to overwrite files changed since that transaction. Repeated rollback walks back through the restored state. Uninstall removes verified owned entries while preserving unrelated edits. It refuses to remove edited or duplicated owned entries. JSON formatting may change during a merge.

An interrupted operation leaves a pending journal. Preview and approve rollback to restore the prior state. If a file matches neither its before nor after state, rollback stops for manual review. Preserve the journal and user edits while resolving the conflict. A rollback interrupted during recovery can itself be rolled back first.

## Storage and limitations

Backups contain the original configuration, which may include secrets. They are stored with restricted permissions under `skillpilot/transactions`. They are retained after uninstall for recovery. Review and remove them manually when no longer needed. Removing backups removes rollback history.

The installer uses an advisory file lock, atomic per-file replacement and hash and permission checks before writes. Other programs do not share the lock, so a concurrent external edit can still race a replacement. It rejects symlinks and hard-linked managed files, and directories writable by other users. Atomic replacement preserves Unix permission bits. Extended attributes, ACLs and ownership are not copied, so review the preview before modifying files that rely on them. It refuses ambiguous JSON keys and conflicting PilotSkill entries. The transaction journal supports recovery across multiple file writes.

The installer has been tested with disposable profiles. A real global installation and live trusted Codex test require separate owner approval.

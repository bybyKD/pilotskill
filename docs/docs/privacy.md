# Privacy and safety

## Local data

The registry stores skill names, descriptions, paths, scope and file hashes locally. Discovery does not execute skill scripts or send metadata to a service. Preview avoids creating a registry.

## Optional evidence

Recording is opt-in. Evidence is stored locally and is distinct from proof that Codex followed a skill or completed a task. Inspect local summaries with `pilotskill stats`.

~~~sh
pilotskill evidence clear --confirm
~~~

This permanently removes evidence in the current scope. Review the scope before running it.

## Configuration changes

The one-line installer writes only the binary to `~/.local/bin`. The separate Codex integration installer previews changes and requires an approval hash. It preserves unrelated settings and retains restricted-permission transaction backups.

Backups can contain secrets from the original configuration. Review their location before sharing a profile or archive.

## Trust boundaries

Skill metadata and tool output should be treated as untrusted. PilotSkill does not run skill scripts, grant hook trust or guarantee Codex compliance. Optional Codex use is subject to your existing Codex configuration.

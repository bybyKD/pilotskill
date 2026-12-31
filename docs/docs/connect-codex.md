# Connect Codex

## Before connecting

The one-line installer adds only the executable. The optional integration changes Codex configuration and requires a separate reviewed approval.

Scan the project you want advice for first

~~~sh
cd /path/to/project
pilotskill scan
~~~

## Preview the plan

~~~sh
pilotskill install
~~~

The preview shows the resolved paths, owned changes and an approval hash. Review the plan before applying it. Existing unrelated settings and hooks are preserved.

:::warning
Applying the plan changes your Codex configuration. Review the paths and changes shown in the preview before using the approval hash.
:::

## Apply the reviewed plan

Replace the placeholder with the hash from your own preview

~~~sh
pilotskill install --approve HASH_FROM_REVIEWED_PREVIEW
pilotskill status
~~~

If relevant files changed, request a new preview. The installer manages the `skillpilot` MCP entry, a prompt hook and a marked instruction block for compatibility with existing installations.

## Review hook trust

Codex requires review of non-managed hooks. Open `/hooks` in Codex, inspect the hook and trust it only if you approve. Restart the session if needed. PilotSkill does not trust hooks on your behalf.

## Verify the scope

Hooks use the last scanned scope. Scan each working directory before expecting advice. The MCP server uses its startup working directory unless `--cwd` is supplied.

## Undo changes

~~~sh
pilotskill rollback
pilotskill uninstall
~~~

Both commands preview first. Use the approval hash from the reviewed plan to apply the desired operation. Backups can contain sensitive configuration and are retained for recovery.

Read the full [installation and rollback guide](https://github.com/bybyKD/pilotskill/blob/main/docs/INSTALLATION.md) for conflict handling and storage details.

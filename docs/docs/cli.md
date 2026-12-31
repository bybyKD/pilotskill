# CLI reference

## Inspect commands

~~~sh
pilotskill --help
pilotskill route --help
pilotskill install --help
~~~

Global options include `--cwd`, `--root`, `--no-default-roots`, `--db` and `--json`.

## Read-only previews

- `pilotskill demo` runs a temporary sample catalog.
- `pilotskill preview "your task"` reads current skill files without creating a registry.
- `pilotskill doctor` checks local health and discovered roots.
- `pilotskill status` inspects installation state.

## Registry and routing

- `pilotskill scan` updates the local index for a scope.
- `pilotskill search testing` searches the last scan.
- `pilotskill skills list` lists indexed skills.
- `pilotskill skills audit` reports metadata and duplicate-name findings.
- `pilotskill route "your task"` recommends up to three skills.
- `pilotskill benchmark` runs offline synthetic suites.

## Integration and evidence

- `pilotskill install` previews optional Codex integration.
- `pilotskill update` previews a local binary integration update.
- `pilotskill rollback` previews restoration of the last owned change.
- `pilotskill uninstall` previews removal of owned entries.
- `pilotskill stats` summarizes opt-in local evidence.
- `pilotskill feedback RUN_ID helpful` records an explicit rating.

Mutation commands require the approval hash from a reviewed preview. See [Connect Codex](connect-codex.html) for the workflow.

## Machine-readable output

~~~sh
pilotskill --json preview "Review this code"
pilotskill route "Review this code" --json
~~~

The MCP server offers compact route responses by default. Clients that need the full response can request full detail. See the [integration reference](https://github.com/bybyKD/pilotskill/blob/main/docs/INTEGRATION.md).

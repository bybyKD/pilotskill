# Codex integration

PilotSkill provides local adapters. The preview-first installer can configure them after explicit approval. It does not trust hooks automatically.

## Interfaces

### Command hooks

```sh
pilotskill hook user-prompt-submit
pilotskill hook --record user-prompt-submit
pilotskill hook --record post-tool-use
```

Codex supplies one JSON event on stdin. The prompt hook uses the event working directory unless `--cwd` is supplied. Scan that exact scope first. It returns a single JSON object containing advisory `UserPromptSubmit` context when there are recommendations. The context includes validated names, IDs and percent-encoded paths, with a 1,000-byte ceiling. It excludes skill descriptions and prompt text.

Invalid input, unavailable data and work exceeding the 500 ms deadline return `{}` with a successful exit. The hook never blocks or approves a Codex action. Input is capped at 128 KiB. The deadline includes stdin and local work.

With `--record`, the prompt hook stores a run and its recommended skill IDs. The optional `PostToolUse` hook records literal references to recommended paths in Bash command input for the same session and turn. This is weak evidence. A reference does not prove a read, execution, comprehension or compliance. Other tools and path spellings can go unobserved. The hook does not retain raw prompts, commands, tool output or session identifiers. Session and turn identifiers are hashed for correlation.

Both hooks need the same database, scope and recording setting. Supply `--relations PATH` before the hook event to use reviewed relationships. Project tags are not inferred by hooks, so rules requiring tags are excluded.

### MCP over stdio

```sh
pilotskill --cwd /path/to/project mcp
pilotskill --cwd /path/to/project mcp --record
```

The server uses the working directory at startup or the explicit `--cwd`. It supports the 2025-11-25 and 2025-06-18 handshake protocol versions. Newer stateless protocol revisions are outside this milestone.

Available tools are `discover`, `search`, `route`, `audit`, `verify` and `stats`. Discovery supports offset and limit pagination. Discovery and search descriptions are capped at 512 characters. Tool data is capped at 256 KiB. The optional `feedback` tool is exposed only with `--record`. With recording enabled, route calls return a run ID. Feedback should be submitted only for an explicit user rating. The server cannot independently verify the source of a rating.

The `route` tool defaults to `detail: "compact"`. It returns a single text content block containing JSON with `skills`, each with its name, path, scope and reasons. When recommendations are blocked, `blocked` and budget information are included. Recording adds `run_id` when enabled. The same routing, verification, budget and relationship checks run in both modes.

Clients that need the previous response shape should pass `detail: "full"`. This returns the full report, including IDs, scores and token estimates, in both text content and `structuredContent`. Clients reading `structuredContent` from earlier versions must opt into full detail. Other tools and the CLI retain their existing response formats.

An explicit RTK request may include a short `tool_hints` field. PilotSkill treats RTK as an external CLI integration and does not run it. Installed Ponytail skills can be selected for relevant tasks. See [token tools](TOKEN_TOOLS.md).

The server accepts newline-delimited JSON-RPC messages up to 256 KiB. Stdout carries protocol messages only. Tool work has a 1.5-second deadline. A timeout returns an error and closes the session to avoid accumulating workers. The server does not execute skill scripts, install configuration or expose a network listener.

## Evidence controls

```sh
pilotskill stats
pilotskill feedback RUN_ID helpful
pilotskill evidence purge --older-than-days 30 --confirm
pilotskill evidence clear --confirm
```

These commands operate on the current scope. The deletion commands require confirmation flags. Statistics include the ten most recent run IDs. A recorded recommendation and a path reference remain distinct from task success or token savings.

## Configuration boundary

Illustrative configuration for a reviewed installation is shown below. Replace paths and preserve existing entries. These examples have not been applied.

```toml
[mcp_servers.skillpilot]
command = "/absolute/path/to/pilotskill"
args = ["--cwd", "/absolute/path/to/project", "mcp"]
```

A command hook can use the `UserPromptSubmit` event and invoke `/absolute/path/to/pilotskill hook user-prompt-submit`. The optional recording hooks must be separately enabled. Preserve existing RTK hooks and unrelated settings. Codex requires review and trust for non-managed hooks. Never bypass that review.

## Verification

The installed CLI reported version 0.164.0 and the hooks feature was enabled. Sample event inputs and actual adapter outputs were validated against the generated schemas from the matching [Codex release](https://github.com/openai/codex/tree/rust-v0.164.0/codex-rs/hooks/schema/generated). Local subprocess tests exercise MCP framing, negotiation, errors, timeouts and hook behavior.

To repeat schema validation, build with `cargo build --locked`, install Python's `jsonschema` in a development environment, then run `python3 scripts/validate-codex-hooks.py`. The script fetches the pinned public schemas. Set `CODEX_SCHEMA_DIR` to use local copies.

Two read-only Codex CLI sessions with PilotSkill MCP completed a route tool call and returned answers containing the expected markers. The [redacted live report](reports/CODEX_INTEGRATION_LIVE.json) records usage and limitations. The run did not capture returned skill names, so it does not establish that the expected skill reached the model or was followed. The test explicitly requested the MCP tool and disabled hooks and host skill discovery.

A separate [local MCP protocol check](reports/CODEX_MCP_OFFLINE.json) verifies expected skill names in actual tool responses using synthetic requests. This check exposed a missing code-review match for a filename. The source now recognizes common code filenames, and the local check passed after that fix. The live sessions ran before the fix. The local check does not establish which arguments the live model sent or how it used the response.

The [local hook checks](reports/CODEX_HOOK_OFFLINE.json) passed synthetic positive and negative events. Two approved local Codex CLI sessions also exercised a reviewed and trusted disposable project hook. The debugging event returned the expected skill and the arithmetic event returned no recommendation. See the [redacted live hook report](reports/CODEX_HOOK_LIVE.json). Desktop and cloud behavior may differ from the local CLI.

To repeat the offline hook checks, build with `cargo build --release --locked` and run `python3 scripts/validate-live-codex.py --check-hooks` or `python3 scripts/validate-live-codex.py --check-mcp`. The live validator defaults to a plan. Running it requires a separately approved budget and `--execute --approve-runs 2`, which consumes Codex usage. Choose a new `--output` path to preserve earlier reports. The validator never retries a failed session.

## Official references

- [Codex hooks](https://developers.openai.com/codex/hooks)
- [Codex MCP](https://developers.openai.com/codex/mcp)
- [MCP tools specification](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)

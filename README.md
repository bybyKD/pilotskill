# PilotSkill

**Automatic skill picker and Codex skill orchestrator**

PilotSkill is a local-first tool for AI agent skill routing. It automatically picks relevant Codex skills for a task, explains its recommendations and provides optional MCP and hook integrations. It also recognizes Ponytail workflows and can advise on using an existing RTK setup.

Recommendations stay local and include reasons. Optional Codex integration requires your approval. PilotSkill cannot guarantee that Codex loaded or followed a skill.

[Quick start](https://bybykd.github.io/pilotskill/) · [Documentation](https://bybykd.github.io/pilotskill/docs/) · [Releases](https://github.com/bybyKD/pilotskill/releases) · [Discussions](https://github.com/bybyKD/pilotskill/discussions)

## Try it in one minute

On x86-64 Windows, open PowerShell and run

```sh
curl -fsSL https://bybykd.github.io/pilotskill/install.sh | sh
```

![PilotSkill routing a debugging task and skipping an unrelated question](docs/demo-tour.gif)

The [installer source](docs/install.sh) pins the release checksums and places the binary in `~/.local/bin`. It leaves Codex settings and your PATH unchanged. If that directory is not on your PATH, run the binary by its full path or add the directory to your shell configuration. The installer refuses to overwrite a different existing file.


Download a native beta archive from [GitHub Releases](https://github.com/bybyKD/pilotskill/releases), verify its checksum and follow the [release guide](docs/RELEASING.md). Builds are provided for Apple Silicon macOS, x86-64 Linux and x86-64 Windows.

With the binary on your PATH, run `pilotskill demo`. From source, run

```sh
cargo run --locked -- demo
cargo run --locked -- preview "Diagnose the bug and write regression tests"
```

The public command is `pilotskill`. Existing integrations retain their `skillpilot` configuration key for compatibility.

The demo uses a temporary sample catalog. Preview reads your current skill files and explains recommendations without creating a registry or changing Codex settings. Use `--cwd /path/to/project` to preview another project. Run `pilotskill preview` without a task to enter one interactively. Preview uses the default routing rules. For reviewed relationships and custom budgets, scan and use `route`.

To keep a local registry, run `pilotskill scan` followed by `pilotskill route "your task"`. To connect Codex, review the [installation guide](docs/INSTALLATION.md) first. The installer requires an explicit approval hash before changing configuration.

## Install ready-to-use skills

PilotSkill includes **26 optional skills** for engineering, testing, security, documentation and lean implementation. Choose a pack or install everything in one command. No separate skill downloads are needed.

```sh
pilotskill skills packs
pilotskill skills install essential       # preview
pilotskill skills install essential --yes # install the three essentials
pilotskill skills install all --yes       # or install all 26
pilotskill scan                           # refresh PilotSkill’s registry
```

Available packs are `essential`, `engineering`, `efficiency`, `documentation`, `security` and `testing`. You can also install one skill, for example `pilotskill skills install tdd --yes`. Existing or modified skill directories are skipped. Remove an unchanged bundled pack with `pilotskill skills uninstall essential --yes`. Use `--skills-dir PATH` for a different location. Restart Codex if it does not discover the skills immediately.

[Browse every skill, upstream source and license](bundles/README.md). Bundled instructions can require external tools. Scripts are never run by the skill installer. The Playwright wrapper can download a package when you run it, so review it first.

The bundled packs require PilotSkill 0.1.0-beta.2 or newer. To upgrade an official macOS or Linux beta 1, 2, 3 or 4 installation, run

```sh
curl -fsSL https://bybykd.github.io/pilotskill/install.sh | sh -s -- --upgrade
```

The installer verifies the existing binary against known release hashes and backs it up before replacing it. Unknown binaries are preserved. Codex integration settings remain unchanged. If you previously connected Codex, review `pilotskill update` and its approval instructions to update the managed integration.

### Project presets

PilotSkill includes curated project presets. List them with `pilotskill skills presets`. Preview or install a preset with

```sh
pilotskill skills install web-dev
pilotskill skills install web-dev --yes
```

Other presets include `rust-dev`, `security-review`, `docs-writing`, `lean-dev` and `product-planning`. Add `--skills-dir .agents/skills` to install inside a project. Presets are available in beta 3 and newer.

## Intelligent Skill Manager

Discover project technologies, get explained recommendations, check skill health and browse the catalog interactively.

```sh
pilotskill skills detect
pilotskill skills recommend "Diagnose the bug and write regression tests"
pilotskill skills doctor
pilotskill ui
pilotskill web
```

The browser workspace brings these tools together locally. PilotSkill also supports trusted GitHub sources with reviewed update previews, pinned team profiles, user-labeled routing evaluation, HTML reports and a maintainer-reviewed marketplace. Skill installation supports Codex and Claude directory targets. See the [complete manager guide](docs/MANAGER.md) for commands, limitations and the submission process.

## What you get

- A Rust CLI with local SQLite search and deterministic skill recommendations.
- Recommendations with paths, reasons, context budgets and safety checks.
- Optional MCP and command-hook adapters, with opt-in local evidence.
- A preview-first installer with rollback and uninstall support.
- Offline benchmarks and disposable integration tests.

## Community

Share routing examples in [Discussions](https://github.com/bybyKD/pilotskill/discussions), or report reproducible problems in [Issues](https://github.com/bybyKD/pilotskill/issues). See the [launch kit](docs/LAUNCH.md) for sharing materials.

## Testing and results

The automated checks run locally. The first build may download Rust dependencies. The offline tests and benchmark do not need a Codex subscription or model calls.

```sh
cargo fmt --check
cargo test --all-targets --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
./target/release/pilotskill benchmark --suite all --iterations 20
```

### Offline routing

The bundled synthetic suites measured the following exact matches in the recorded regression run.

| Suite | Exact matches | Prohibited recommendations |
| --- | ---: | ---: |
| Core | 24/24 | 0 |
| Stress | 15/16 | 0 |
| Holdout | 23/24 | 0 |

These fixtures were authored during development. They provide regression coverage and do not establish accuracy on an independent skill catalog. The [routing report](docs/reports/ROUTING_IMPROVEMENT.json) includes mismatches and timings.

### MCP context size

In four synthetic requests, compact responses used **46.2% fewer text bytes** than full responses. The compact wire response was 66.6% smaller than the full response. These measurements depend on path length and client behavior and do not establish model-token savings.

```sh
python3 scripts/measure-mcp-context.py --binary target/release/pilotskill
```

See the [context review](docs/CONTEXT_REVIEW.md) for the method and compatibility details.

### Codex integration validation

Two read-only Codex CLI sessions completed PilotSkill MCP route calls. The [live report](docs/reports/CODEX_INTEGRATION_LIVE.json) records usage and evidence limits. [Synthetic hook checks](docs/reports/CODEX_HOOK_OFFLINE.json) passed locally. Live hook trust and automatic skill compliance remain unverified.

### Live Codex pilot

Two disposable coding tasks ran once per configuration with GPT-6 Luna at medium effort. The table totals both tasks.

| Configuration | Input tokens | Uncached input | Output tokens | Checks passed |
| --- | ---: | ---: | ---: | ---: |
| Baseline | 176,858 | 12,035 | 1,367 | 2/2 |
| PilotSkill | 244,686 | 17,071 | 1,708 | 2/2 |
| PilotSkill + RTK | 196,262 | 23,898 | 1,607 | 2/2 |
| PilotSkill + RTK + Ponytail | 253,877 | 11,435 | 2,060 | 2/2 |

The pilot used explicit RTK commands and a copied Ponytail skill with hooks disabled. The checks cover specified behavior and test preservation. This small sample does not establish general quality gains, token savings or subscription quota savings. [Read the full pilot report](docs/TOKEN_TOOLS.md).

Live tests consume Codex usage and require an agreed budget. The [pilot runner](scripts/pilot-token-tools.py) defaults to a plan and requires `--execute` to start model sessions.

## Run locally

Install a stable Rust toolchain with Cargo, then run from this repository. The lockfile pins dependencies.

```sh
cargo test --all-targets --locked
cargo run --release --locked -- benchmark --suite all --iterations 20
cargo run --locked -- doctor
cargo run --locked -- scan
cargo run --locked -- search debugging --limit 5
cargo run --locked -- skills list
cargo run --locked -- skills audit
cargo run --locked -- route "Diagnose the bug and add regression tests"
```

The first build may download dependencies. Once built, the CLI works offline. Use `--help` for options.

```sh
cargo run --locked -- --cwd /path/to/project scan
cargo run --locked -- --cwd /path/to/project search testing
cargo run --locked -- --no-default-roots --root /path/to/skills --db /path/to/registry.sqlite3 scan --json
cargo run --locked -- --no-default-roots --root /path/to/skills --db /path/to/registry.sqlite3 search testing --json
```

Scan and search must use the same working directory and root options. The database defaults to the user application-data directory. Override it with `--db` or `SKILLPILOT_DB`. Search reads the last successful scan for that scope. Run scan again after skill files change.

## Discovery and privacy

Default discovery checks `.agents/skills` from the working directory up to the Git root, the user's `~/.agents/skills`, and `/etc/codex/skills`. Without a Git root, only the working directory's project root is checked. Additional roots can be supplied with `--root`. Plugin caches and other locations are excluded unless explicitly supplied.

The registry stores names, descriptions, paths, scope and file hashes locally. It does not execute skill scripts or send data to a service. Discovery describes files found on disk and cannot establish which skills are enabled in the current Codex session. Duplicate names are reported without merging their paths. Scan warnings identify skipped metadata or links.

Visit the [PilotSkill landing page](https://bybyKD.github.io/pilotskill/) or browse the [documentation](https://bybyKD.github.io/pilotskill/docs/) for guides and searchable commands.

## Guides

- [Installation, updates and rollback](docs/INSTALLATION.md)
- [Beta packaging and release guide](docs/RELEASING.md)
- [Codex integration](docs/INTEGRATION.md)
- [Routing and relationships](docs/ROUTING.md)
- [CLI reference](docs/CLI.md)
- [Security and privacy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)
- [Benchmark methodology](BENCHMARKS.md)
- [Model routing research](docs/MODEL_ROUTING_RESEARCH.md)

## License

[MIT](LICENSE)

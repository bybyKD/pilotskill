# CLI command contract

See the [Intelligent Skill Manager guide](MANAGER.md) for discovery, updates, profiles, dashboards and marketplace commands.

These are the intended management commands. `scan`, `search` and `doctor` were implemented in Milestone 1. `skills list`, `skills audit` and `route` are implemented in Milestone 2. `mcp`, `hook`, `stats`, `feedback` and `evidence` are implemented in Milestone 3. `install`, `status`, `update`, `rollback` and `uninstall` are implemented in Milestone 4. The offline `benchmark` command is implemented in Milestone 5. Names and options may be refined during design review.

| Command | Purpose | Milestone |
| --- | --- | --- |
| `pilotskill demo` | Try a temporary sample catalog without setup | Beta |
| `pilotskill preview "your task"` | Discover current skill files and preview advice without creating a registry. Omit the task for interactive input. | Beta |
| `pilotskill install` | Preview the integration changes, then apply only after explicit approval | 4 |
| `pilotskill status` | Show registry health, integration state and installed version | 4 |
| `pilotskill doctor` | Check registry health and skill roots, later integration health | 1, expanded in 4 |
| `pilotskill skills presets` | List curated project skill combinations | Source after beta 2 |
| `pilotskill skills packs` | List bundled skills, packs and licenses | Beta |
| `pilotskill skills install <pack, skill, or all>` | Preview bundled skill or preset installation; add `--yes` or `--approve HASH` to apply | Beta |
| `pilotskill skills uninstall <pack, skill, or all>` | Preview removal of unchanged bundled skills | Beta |
| `pilotskill skills list` | List indexed skills with scope and paths | 2 |
| `pilotskill skills audit` | Report duplicate names, invalid metadata and other static findings | 2 |
| `pilotskill route "your prompt"` | Return a bounded, explained skill recommendation, including an empty result when appropriate | 2 |
| `pilotskill benchmark` | Run reproducible offline evaluation and report results | 5 |
| `pilotskill stats` | Summarize locally recorded decisions and evidence when enabled | 3 |
| `pilotskill update` | Preview a version update and any integration changes before approval | 4 |
| `pilotskill rollback` | Preview and safely revert the last owned installation change | 4 |
| `pilotskill uninstall` | Remove only owned integration entries after preview and approval | 4 |

Keep `scan` and `search` as direct registry operations. The `skills` subcommands provide a grouped management interface. Read-only commands should not change global settings. Mutation commands must show their intended changes, preserve unrelated settings and detect drift. Update must not silently download or install a binary. Distribution and update sources require review before implementation.

Statistics must distinguish observed evidence from verified compliance and must not imply token savings without measured comparisons. Benchmark network or paid model runs require a separately agreed budget and approval.

The benchmark accepts `--suite core|stress|holdout|all` and `--iterations 1..200` and always emits JSON. It uses a temporary synthetic catalog and never opens the user registry. See [benchmark methodology](../BENCHMARKS.md).

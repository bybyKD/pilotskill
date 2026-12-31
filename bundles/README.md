# Bundled skills

PilotSkill embeds 26 optional third-party skills. Each entry links to its exact upstream revision. Review the upstream instructions and licenses before use. The collection is curated for coding agents and is not an endorsement by the authors.

## Install and remove

```sh
pilotskill skills packs
pilotskill skills install essential
pilotskill skills install essential --yes
pilotskill skills install all --yes
pilotskill scan
pilotskill skills uninstall essential
pilotskill skills uninstall essential --yes
```

Without `--yes`, install and uninstall only show a plan. For a separate approval step, pass the plan’s `approval` value with `--approve HASH`. Use `--skills-dir PATH` to select a different destination. The default is `~/.agents/skills`. Install a single skill with its name in place of a pack. Source builds after beta 2 also support project presets. List them with `pilotskill skills presets` and install one with `pilotskill skills install web-dev --yes`.

Existing or modified directories are skipped. Uninstall removes only an unchanged copy with matching PilotSkill provenance. Restart Codex if it does not discover new skills immediately. Scan updates PilotSkill’s local registry. Installing skills does not configure Codex hooks or run their scripts.

The embedded files install without fetching upstream content. Individual workflows can require separate tools. For example, the Playwright wrapper invokes `npx --yes --package @playwright/cli` when run and may download code. Review scripts and their dependencies before executing them. Some upstream skills reference other skills or external services.

## Catalog

### documentation

| Skill | License |
| --- | --- |
| [pdf](https://github.com/openai/skills/tree/49f948faa9258a0c61caceaf225e179651397431/skills/.curated/pdf) | Apache-2.0 |
| [writing-for-agents](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/productivity/writing-for-agents) | MIT |

### efficiency

| Skill | License |
| --- | --- |
| [ponytail](https://github.com/DietrichGebert/ponytail/tree/c01848810e995f356b91dfcf5d1d24fa8c5dda67/skills/ponytail) | MIT |
| [ponytail-audit](https://github.com/DietrichGebert/ponytail/tree/c01848810e995f356b91dfcf5d1d24fa8c5dda67/skills/ponytail-audit) | MIT |
| [ponytail-review](https://github.com/DietrichGebert/ponytail/tree/c01848810e995f356b91dfcf5d1d24fa8c5dda67/skills/ponytail-review) | MIT |

### engineering

| Skill | License |
| --- | --- |
| [cli-creator](https://github.com/openai/skills/tree/49f948faa9258a0c61caceaf225e179651397431/skills/.curated/cli-creator) | Apache-2.0 |
| [codebase-design](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/codebase-design) | MIT |
| [domain-modeling](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/domain-modeling) | MIT |
| [grill-with-docs](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/grill-with-docs) | MIT |
| [grilling](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/productivity/grilling) | MIT |
| [handoff](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/productivity/handoff) | MIT |
| [implement](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/implement) | MIT |
| [implement-spec](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/implement-spec) | MIT |
| [improve-codebase-architecture](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/improve-codebase-architecture) | MIT |
| [pr](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/pr) | MIT |
| [prototype](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/prototype) | MIT |
| [research](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/research) | MIT |
| [teach](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/productivity/teach) | MIT |
| [to-spec](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/to-spec) | MIT |
| [to-tickets](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/to-tickets) | MIT |

### essential

| Skill | License |
| --- | --- |
| [code-review](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/code-review) | MIT |
| [diagnosing-bugs](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/diagnosing-bugs) | MIT |
| [tdd](https://github.com/mattpocock/skills/tree/558baad362af1352fb24c7998d758ba15ed8d581/skills/engineering/tdd) | MIT |

### security

| Skill | License |
| --- | --- |
| [security-best-practices](https://github.com/openai/skills/tree/49f948faa9258a0c61caceaf225e179651397431/skills/.curated/security-best-practices) | Apache-2.0 |
| [security-threat-model](https://github.com/openai/skills/tree/49f948faa9258a0c61caceaf225e179651397431/skills/.curated/security-threat-model) | Apache-2.0 |

### testing

| Skill | License |
| --- | --- |
| [playwright](https://github.com/openai/skills/tree/49f948faa9258a0c61caceaf225e179651397431/skills/.curated/playwright) | Apache-2.0 |

## Attribution and changes

- [Matt Pocock’s skills](https://github.com/mattpocock/skills) and [Ponytail](https://github.com/DietrichGebert/ponytail) are distributed under MIT. The upstream license is included with each skill.
- [OpenAI skills](https://github.com/openai/skills) entries are Apache-2.0. The license and applicable notices are included. This upstream repository is deprecated, so these are pinned snapshots.
- The Playwright instructions use the PilotSkill installation directory convention in place of the upstream default path. Other bundled instructions are retained from the pinned sources. Each installation adds a `PILOTSKILL-SOURCE.json` provenance file.
- Collections without a clear redistribution license were excluded. Upstream changes are not automatically fetched or executed.

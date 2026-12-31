# Intelligent Skill Manager

PilotSkill works locally by default. Recommendations, project detection, profiles, the terminal browser and the built-in catalog do not call a model or fetch remote code. Network access occurs only when you explicitly run a source check, fetch, update or external marketplace install.

## Discover and install

```sh
pilotskill skills detect
pilotskill skills recommend "Build a React website"
pilotskill skills presets
pilotskill skills install web-dev --project
pilotskill skills install web-dev --project --yes
pilotskill ui
```

For the interactive terminal browser, use `pilotskill ui` for the default user directory or `pilotskill ui --skills-dir .agents/skills` for a project. Search with `/query`, enter a number to preview a skill, and confirm with `y` to install. Use `--cwd PATH` to detect another project. Recommendations use the installed catalog, pinned bundles and reviewed marketplace descriptions. An empty result is valid.

The default destination is `~/.agents/skills`. `--project` selects `.agents/skills` under the working directory. `--agent claude` selects `~/.claude/skills` or `.claude/skills` with `--project`. Agent support covers skill files. Some upstream instructions mention Codex-specific tools and may need adaptation. PilotSkill does not configure Claude hooks or MCP. Use `--skills-dir` for an explicit destination instead.

## Local browser workspace

```sh
pilotskill web
pilotskill --cwd /path/to/project web --measurements /path/to/results.json
```

Open the printed loopback address. The workspace shows project detection, the skill library, recommendations, trusted source checks, measurements and the marketplace. It installs into the project's `.agents/skills` by default. Use `--skills-dir PATH` to choose another destination and `--port NUMBER` for a fixed port. Stop it with Ctrl+C.

Installation and removal require a reviewed preview. Existing modified skill files are preserved. Source checks contact GitHub only when requested. The server listens on 127.0.0.1 and uses a per-session token and origin checks for changes. Do not expose or proxy the workspace to the internet. Measurements are read from the supplied local file and evidence is shown only when a local registry exists.

## Health and updates

```sh
pilotskill skills doctor
pilotskill skills audit
pilotskill skills check-bundles tdd
pilotskill skills check-bundles all
```

The doctor reports duplicate names, reviewed conflicts and possible description overlap. Overlap is a review hint. It cannot establish that arbitrary instructions contradict each other. The registry audit also reports scan warnings and changed files after a scan.

Bundled skills are pinned to the release. `check-bundles` compares upstream Git trees with those pinned revisions and reports links for review. To get a reviewed bundled update, install a newer PilotSkill release. It never replaces a modified bundle.

## Trusted GitHub sources

Choose a repository and a skill directory containing `SKILL.md` and a redistribution license. Review its instructions, scripts and dependencies first.

```sh
pilotskill sources add my-skill owner/repo --path skills/my-skill --reference main
pilotskill sources add my-skill owner/repo --path skills/my-skill --reference main --yes
pilotskill skills check my-skill
pilotskill skills fetch my-skill
pilotskill skills fetch my-skill --approve HASH_FROM_PREVIEW
pilotskill skills update my-skill
pilotskill skills update my-skill --approve HASH_FROM_PREVIEW
```

Each check fetches the configured Git reference over HTTPS into a temporary bare repository. It reads files without checking out or running scripts. The preview lists changed files, the exact commit and a comparison link. Applying re-fetches and verifies the approval hash. Local edits, extra files and conflicting directories block replacement. The configured source is stored in `~/.config/pilotskill/sources.json`. Use `--state-dir PATH` on source commands and `--skills-dir PATH` on skill commands for isolated testing. Git must be installed. Source directories must include their license. Review the upstream license and security implications yourself.

## Team profiles

```sh
pilotskill profile export rust-dev --output team-skills.json
pilotskill profile apply team-skills.json --skills-dir .agents/skills
pilotskill profile apply team-skills.json --skills-dir .agents/skills --approve HASH_FROM_PREVIEW
```

Profiles pin upstream revisions and embedded file fingerprints. Commit the JSON to your repository for teammates to review. Applying fails if the local PilotSkill catalog cannot reproduce the pins. Existing modified skills are skipped. Export creates a new file and never overwrites one.

## Routing evaluation

Supply a JSON array of labeled cases to evaluate your own tasks without model calls.

```json
[
  {"id":"bug","prompt":"Diagnose the bug","expected":["diagnosing-bugs"],"prohibited":["pdf"]},
  {"id":"simple","prompt":"What is 2 + 2?","expected":[]}
]
```

```sh
pilotskill skills evaluate --cases cases.json
pilotskill benchmark --suite all
```

The report includes exact matches and prohibited recommendations. The existing benchmark uses synthetic fixtures. User-labeled cases can measure behavior on your own task distribution. Neither measures actual Codex instruction compliance.

## Token and quality dashboard

```sh
pilotskill dashboard --measurements docs/reports/TOKEN_TOOLS_LIVE.json --output results.html
```

Open the generated file in a browser. The dashboard also accepts a JSON array of objects with `configuration`, `task`, `input_tokens`, `cached_input_tokens`, `output_tokens`, `checks_passed` and `checks_total`. Total input includes cached input. The report uses supplied measurements and quality checks. It does not infer token savings, billing or subscription usage. Output files must be new.

## Marketplace

```sh
pilotskill marketplace list
pilotskill marketplace list security
pilotskill marketplace submit owner/repo --path skills/example --reference FULL_COMMIT_SHA
```

Submission prints a prefilled GitHub issue link for the creator to review and submit. Maintainers review redistribution rights, instructions, dependencies and a disposable installation before adding a pinned listing to `marketplace/reviewed.json` in a pull request. Each listing records a source, description, license and reviewer. After a release containing the listing, use `pilotskill marketplace install ALIAS` to preview and `--approve HASH_FROM_PREVIEW` to install. The built-in catalog is available immediately through `skills install`. The marketplace has no automatic approval or publishing service.

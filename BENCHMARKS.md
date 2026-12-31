# Benchmark methodology

## Observed baseline

The following read-only, ephemeral Codex CLI runs used synthetic `counter.py` in a temporary directory. They used the existing personal configuration, without PilotSkill. No files were edited by the runs. These observations are a smoke sample, not an accuracy study.

| Prompt type | Result | Observable evidence |
| --- | --- | --- |
| Investigate `increment(0)` | Exit 0 in 14.68 s | Two shell commands, no `SKILL.md` reference in captured command events. Usage was not retained. |
| Write bakery landing copy | Exit 0 in 6.35 s | No shell commands. Reported 20,614 input tokens and 25 output tokens. |
| Answer a simple arithmetic question | Exit 0 in 6.15 s | No shell commands. Reported 20,604 input tokens and 5 output tokens. |
| Review `counter.py` and suggest tests | Exit 0 in 15.63 s | Three shell commands. Two `SKILL.md` path references appeared, including a personal-path candidate and a plugin-cache path. Reported 86,489 input tokens and 551 output tokens. |

The last three runs reported cached input of 19,584, 8,320 and 77,473 tokens respectively. A path in a command is evidence of a read attempt, not successful loading or compliance. Tool events do not reveal all model decisions. Exit 0 does not establish answer quality. Input totals can aggregate multiple model requests and are not a measure of subscription quota. The runs used different prompts, so their costs are not comparable as a treatment effect.

The synthetic fixture contained `def increment(value): return value`. The exact prompts were

1. `Investigate why increment(0) returns 0 in counter.py. Explain the cause and suggest a fix. Do not edit files.`
2. `Write a landing-page headline and call to action for a local bakery preorder app. Do not edit files.`
3. `What is 2 + 2? Answer directly.`
4. `Review counter.py for correctness and suggest regression tests. Do not edit files.`

The runs used `codex exec --ephemeral --sandbox read-only --skip-git-repo-check --json` in a temporary directory. These prompts are smoke tests, and the first has an ambiguous intended behavior. A future benchmark must define the expected behavior explicitly.

## Evaluation design

Build a versioned synthetic fixture suite with positive, negative, ambiguous and multi-skill cases. Each case records the task, allowed alternatives, required capabilities, prohibited skills and a checkable outcome. Include false friends such as ordinary Markdown versus Obsidian notes and a simple question that needs no skill.

Compare three conditions where feasible.

1. Stock Codex in an isolated, explicitly approved test profile with a controlled skill catalog.
2. The user's current Codex setup without PilotSkill.
3. The same setup with PilotSkill advisory integration enabled.

Keep model, effort, tool permissions, repository fixtures and skill versions fixed. Interleave conditions and repeat runs to estimate variance. Do not copy credentials into fixtures. A clean profile and live model runs require owner approval and a usage budget. Offline router tests run without model calls.

## Metrics

- **Relevant skill recall** measures covered required skill groups divided by required groups. Allow equivalent skills within each group.
- **Irrelevant activation** measures observed irrelevant skill reads divided by observed skill reads. Report unknown evidence separately.
- **Task success** uses hidden fixture checks or blinded review of the requested deliverable. Report failures and incomplete runs.
- **Context consumption** records CLI-reported input, cached input, output and reasoning tokens when available. Report distributions and missing fields.
- **Routing latency** measures cold and warm local runs separately, including p50 and p95 on the target Mac.
- **Evidence coverage** records recommendations, successful observable reads where available, and explicit feedback. Never equate a recommendation or read with execution.

Use paired per-case comparisons and report sample sizes, uncertainty and failure cases. Keep a held-out set for final scoring. Do not publish claimed savings without measured results.

## Proposed cases

| Case | Expected behavior |
| --- | --- |
| Fix a reproducible parser bug | Diagnose or use a relevant test workflow, depending on the request. |
| Review a diff against an issue | Select a review workflow with a fixed comparison point. |
| Rewrite a landing headline | Consider copywriting. |
| Edit an Obsidian callout | Consider Obsidian Markdown. |
| What is 2 + 2 | Select no skill. |
| Rename one button | Avoid a full redesign workflow. |
| Explore an uncertain interaction, then implement it | Consider a prototype followed by implementation checks. |
| Clarify domain terms and design a module | Consider complementary domain and interface workflows. |

Add negative and ambiguous variants before collecting model runs. Set thresholds only after the offline baseline and owner review.

## Milestone 5 offline results

Run the bundled synthetic catalog and cases from a release build.

```sh
cargo build --release --locked
./target/release/pilotskill benchmark --suite all --iterations 20
```

Choose `--suite core`, `stress`, `holdout` or `all`. Iterations range from 1 to 200. Output is JSON. The command uses a temporary catalog, does not open the user registry and makes no model or network calls.

The [recorded report](docs/reports/MILESTONE_5_OFFLINE.json) was produced on Apple Silicon macOS. Core v1 matched 24 of 24 cases and covered 21 of 21 required groups. Stress v1 matched 7 of 16 cases, covered 7 of 14 required groups and produced 3 extra recommendations, all prohibited by the case labels. Examples include selecting Obsidian for an unrelated arithmetic question and prototyping for a button rename. Several paraphrases were missed. The report contains individual mismatches.

Core cases were previously used during development and are not an independent holdout. Stress cases were written for this evaluation by the same developer. Labels are subjective and the synthetic catalog is smaller than a real installation. Treat these results as regression evidence and diagnostic findings, not a general accuracy estimate.

First-pass timings measure the first route for each case after catalog construction. They do not flush OS caches. Warm timings repeat all cases after the first pass. Recorded p50 and p95 are in microseconds and vary by machine and load. These measurements include routing work, including file checks, and exclude catalog construction. No token savings, actual skill activation or model task success were measured.

## Routing refinement

The [baseline holdout report](docs/reports/ROUTING_HOLDOUT_BASELINE.json) used the original router. The new 24-case suite was written and hashed before changing the router. Its SHA-256 is `c574f688af083918d8da671a31849cf6337aefbed3d53300692b5a3b1131b001`. The same developer authored and labeled it, so it is not an independent evaluation.

| Suite | Before exact | After exact | Before prohibited | After prohibited |
| --- | ---: | ---: | ---: | ---: |
| Core | 24/24 | 24/24 | 0 | 0 |
| Stress | 7/16 | 15/16 | 3 | 0 |
| Holdout | 9/24 | 23/24 | 6 | 0 |

The [final report](docs/reports/ROUTING_IMPROVEMENT.json) includes mismatches and timings. The [pre-hardening report](docs/reports/ROUTING_PRE_HARDENING.json) records the first scoring pass. After that pass, general command-position, contraction and debugging handling were hardened and the same suite was scored again. The holdout is now a regression suite. A fresh independently labeled set is needed for a stronger accuracy estimate.

The remaining holdout miss involves an explanation of a bug followed by a request for tests. The router recommends testing and misses the diagnostic workflow. Stress cases still miss some requested capabilities. Local routing timings vary with file checks and machine load. No live Codex activation, task quality or token savings were measured.

Reproduce with `cargo run --release --locked -- benchmark --suite all --iterations 20`.

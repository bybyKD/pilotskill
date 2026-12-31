# Token tools and live comparison

## Routing

PilotSkill recognizes installed Ponytail implementation, simplicity review, repository audit, debt, gain and help skills. A recommendation still requires a matching indexed skill. It preserves the normal verification and context limits. Explicit requests for RTK produce a short tool hint when appropriate. RTK is a CLI and hook integration, so PilotSkill does not index it as a skill, install it or execute it. Existing RTK configuration remains untouched.

Ponytail encourages small, complete implementations. Its effect on code size and model usage depends on the task. RTK filters supported command output. Both can introduce overhead or hide detail needed for a task, so inspect full output when needed.

## Live pilot

The owner approved up to eight GPT-6 Luna medium sessions. Two disposable Python coding tasks ran once in each configuration. The baseline used ordinary commands. PilotSkill used MCP advice. RTK configurations explicitly invoked the installed CLI for log inspection and tests. The combined configuration supplied a copy of the installed Ponytail skill through the temporary PilotSkill registry. Hooks, plugins and host skill discovery were disabled in the sessions. This tests explicit tool use and does not verify automatic global hook activation.

The first three sessions completed before a setup typo stopped the script. The typo was corrected and the remaining five sessions ran without repeating the first three. No additional live sessions were run. All eight passed the narrow behavior checks and retained the original tests. The logs recorded RTK commands in both RTK configurations and a command referencing the Ponytail skill file in both combined sessions. These observations do not prove successful filtering or instruction compliance.

| Configuration | Input tokens | Cached input | Uncached input | Output tokens | Passed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Baseline | 176,858 | 164,823 | 12,035 | 1,367 | 2/2 |
| PilotSkill | 244,686 | 227,615 | 17,071 | 1,708 | 2/2 |
| PilotSkill + RTK | 196,262 | 172,364 | 23,898 | 1,607 | 2/2 |
| PilotSkill + RTK + Ponytail | 253,877 | 242,442 | 11,435 | 2,060 | 2/2 |

PilotSkill + RTK used 19.8% fewer total input tokens than PilotSkill alone, and 11.0% more than baseline. The combined configuration used 43.5% more input tokens than baseline. Its uncached input was 5.0% lower than baseline, while the RTK configuration's uncached input was higher. Cache behavior differed. Output tokens are reported separately. These figures do not measure subscription quota or billing.

One run per task and configuration is too small to establish reliable savings or equivalent quality. There was no Ponytail-only arm, so its independent effect cannot be isolated. The checks cover specified behavior and test preservation, with no blinded review of code quality. Tasks and tool-use instructions also differ from normal automatic integration.

## Evidence and reproduction

The [redacted run report](reports/TOKEN_TOOLS_LIVE.json) contains usage, tool-call counts and checks. The runner saves no raw conversations or credentials. To preview the plan after building the release binary, run

```sh
cargo build --release --locked
python3 scripts/pilot-token-tools.py \
  --rtk /path/to/rtk \
  --ponytail-skill /path/to/ponytail/SKILL.md \
  --output /path/to/new-report.json
```

A new live experiment requires owner approval of a model, effort, run limit and usage budget. The `--execute` option starts live runs and can consume usage. The runner uses a disposable workspace and checks generated code with the macOS sandbox. The `--resume` option skips completed runs in an existing report.

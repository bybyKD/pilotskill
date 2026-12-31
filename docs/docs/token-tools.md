# RTK and Ponytail

## Ponytail skills

PilotSkill recognizes installed Ponytail workflows for implementation, simplicity review, audits and related tasks. A skill must be present in the indexed catalog to be recommended.

~~~sh
pilotskill scan
pilotskill route "Review this change for unnecessary complexity"
~~~

Recommendations remain advisory. Read the selected skill instructions through your normal Codex workflow.

## RTK

RTK is a separate command-line integration. PilotSkill can provide a short hint when a task explicitly requests RTK. It does not install, execute or reconfigure RTK.

Keep existing RTK hooks when reviewing the optional Codex integration plan. PilotSkill’s installer preserves unrelated hook groups.

## What the measurements show

The published live pilot compared two disposable tasks across four configurations. All eight sessions passed the narrow behavior checks. PilotSkill plus RTK used 19.8% fewer total input tokens than PilotSkill alone and 11.0% more than baseline.

The combined PilotSkill, RTK and Ponytail configuration used 43.5% more total input tokens than baseline. Cached and uncached input differed across runs. These results do not establish general token or subscription-quota savings.

## Read the evidence

The [full token tools report](https://github.com/bybyKD/pilotskill/blob/main/docs/TOKEN_TOOLS.md) describes the method and limitations. Live experiments consume Codex usage and should run only with an agreed budget.

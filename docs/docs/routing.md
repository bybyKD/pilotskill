# Route a task

## Run a route

Scan the project first, then describe the task

~~~sh
pilotskill scan
pilotskill route "Diagnose the bug and add regression tests"
~~~

Use `--json` for machine-readable output. A route can return zero to three recommendations.

## How selection works

The router uses local action and object rules plus indexed skill metadata. Explicit requests using the full skill name can nominate a skill. Negation and explanatory questions are handled with heuristics, so indirect or ambiguous requests can be missed.

Candidates are ranked deterministically. The router excludes ambiguous names, stale files, incompatible scopes and unresolved dependencies. It respects reviewed conflicts and prerequisites when provided.

## Set a context budget

~~~sh
pilotskill route "Prototype the interaction" --budget 4000 --max-skills 2
~~~

The default budget is 8,000 estimated tokens. The estimate uses file bytes divided by four, rounded up. It is a rough full-file estimate, not a tokenizer count or proof of savings.

## Reviewed relationships

Pass a reviewed JSON relationships file with `--relations`. PilotSkill does not infer dependencies or conflicts from skill instructions.

~~~sh
pilotskill route "Prototype the interaction" --relations ./relationships.json --project-tag web
~~~

See the [routing reference](https://github.com/bybyKD/pilotskill/blob/main/docs/ROUTING.md) for the relationship schema and ranking details.

## Interpret an empty result

An empty recommendation can mean the task needs no skill, a matching file was excluded or the catalog is out of date. Check the scope and run `pilotskill skills audit` before adjusting the budget.

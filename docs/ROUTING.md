# Routing guide

Run a scan for the working directory and use the same root options for routing.

```sh
pilotskill scan
pilotskill skills list
pilotskill skills audit
pilotskill route "Diagnose the bug and add regression tests"
pilotskill route "Review this code" --json
pilotskill route "Prototype the interaction" --budget 4000 --max-skills 2
```

The router is local and deterministic for the same catalog, policy, prompt and file contents. It does not call a model or execute skill instructions. Advice does not activate a skill in Codex.

## Selection

A small set of English action and object rules nominates known workflows. The matcher separates sentences and coordinated clauses, checks command positions and suppresses the remainder of a negated clause. Explicit requests such as `use tdd` can nominate any indexed skill. Spell the full skill name, including hyphens, to avoid matching another skill with the same prefix. A prompt containing only a skill name can nominate it directly. Ordinary word overlap alone does not nominate a skill. Explanatory questions are skipped. These heuristics can miss indirect requests, misread conjunctions or confuse quoted text with commands. They do not provide a full language parser.

Candidates receive 100 points for intent, 10 per additional matching reason and up to 10 points for shared metadata words. Ties use the stable path-derived ID. One alternative per intent is selected where possible. The router excludes ambiguous names, stale or unavailable files, incompatible scopes and unresolved dependencies. It orders prerequisites before their dependents and enforces conflicts in both directions. A maximum of three skills is allowed.

The default budget is 8,000 estimated tokens. Each selected file costs its byte size divided by four, rounded up. This is a rough full-file estimate, not a tokenizer count or a measured saving. A group that exceeds the budget is skipped as a whole.

## Reviewed relationships

No relationships are inferred from skill bodies. Supply a reviewed JSON file explicitly when needed.

```json
{
  "skills": {
    "prototype": {
      "requires": ["codebase-design"],
      "conflicts": ["unslop"],
      "scopes": ["project", "user"],
      "requires_tags": ["web"]
    }
  }
}
```

```sh
pilotskill route "Prototype the interaction" --relations ./relationships.json --project-tag web
```

Names match frontmatter names case-insensitively. Empty scope and tag lists impose no restriction. Tags are provided by the caller, using lowercase ASCII letters, digits and hyphens. Missing required tags exclude the skill. The file is limited to 64 KiB, and cycles or invalid policy fields cause an error. Missing dependencies exclude the requesting candidate. Review relationships before using them.

## Audit and privacy

`skills audit` reports duplicate names, warnings from the last scan and indexed files whose content or path has changed. Rescan to discover new files or refresh stale entries. Opening an older version 1 database for scanning migrates it to version 2. Read-only commands require the current schema.

Discovery cannot establish which skills Codex has enabled. Only use roots you trust and review recommendations before acting on them. Prompts supplied on the command line may appear in shell history or process listings. The router does not save prompts in the registry.

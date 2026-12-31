# What is PilotSkill?

## The problem

A growing skill library makes it harder to remember which workflow fits a task. PilotSkill reads local skill metadata and recommends a small set of relevant skills with reasons.

## What happens locally

- Discovery finds skill files in supported roots.
- Routing uses deterministic rules and reviewed metadata to rank candidates.
- Preview shows advice without creating a registry.
- Optional MCP and hook adapters can provide recommendations to Codex.

## What PilotSkill cannot do

Codex controls its own skill loading and execution. A recommendation cannot prove that Codex read or followed a skill. PilotSkill does not execute skill scripts or call a model to rank them.

## Choose your path

- Start with [Quick start](index.html) for a first preview.
- Read [Routing](routing.html) to understand a decision.
- Read [Privacy and safety](privacy.html) before connecting integrations.

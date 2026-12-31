# MCP context review

## Change

The default MCP route response now contains one text block with compact JSON. It retains all selected skill names, paths, scopes and reasons, plus blocking information and budget details when applicable. Recording still returns the run ID. The full report remains available through `detail: "full"`, including the previous structured response. Existing clients relying on `structuredContent` must request full detail.

Routing, ranking, verification, relationships and token budgets are unchanged. The compact response omits IDs, scores and routine budget totals. Skill instructions still need to be read and followed when relevant.

## Offline measurement

A local Apple Silicon run measured four synthetic requests with zero, one or two selected skills. The full response used 3,494 wire bytes and the compact response used 1,168, a 66.6% reduction. The text block alone fell from 1,495 to 804 bytes, a 46.2% reduction. Absolute sizes vary with local path length.

Wire size includes the former duplicate structured representation. Clients may expose only the text block to the model. These are byte measurements, not model token counts, billing or quota savings.

The measurement checks that compact and full responses agree on every selected skill's actionable fields and on blocking reasons. Integration tests cover recording, duplicate names and invalid detail values. Existing routing fixtures and Rust checks remain unchanged.

## Reproduce

```sh
cargo build --release --locked
python3 scripts/measure-mcp-context.py --binary target/release/pilotskill
```

No live model sessions were run for this change. The effect on end-to-end task quality and Codex usage remains unmeasured. A paired live comparison needs a separately agreed model and usage budget.

# Benchmarks

## Run offline suites

~~~sh
pilotskill benchmark --suite all --iterations 20
~~~

The benchmark uses temporary synthetic catalogs and emits JSON. Choose `core`, `stress`, `holdout` or `all`. It does not need a model call.

## Recorded routing results

The recorded development regression run matched 24 of 24 core cases, 15 of 16 stress cases and 23 of 24 holdout cases. No prohibited recommendations were recorded in those suites.

These fixtures were authored during development. They provide regression coverage and do not establish accuracy on independent catalogs.

## Context measurements

Four synthetic MCP requests showed 46.2% fewer text bytes with compact responses and a 66.6% smaller wire response. Path lengths and client behavior affect these measurements. Bytes do not measure model tokens or billing.

## Live pilot limitations

The [token tools report](token-tools.html) covers eight live sessions and their narrow checks. It did not establish consistent token savings. New live runs need an agreed usage budget.

Read the [benchmark methodology](https://github.com/bybyKD/pilotskill/blob/main/BENCHMARKS.md) and [routing report](../reports/ROUTING_IMPROVEMENT.json) for details.

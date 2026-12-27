# Proposal

## Why

The first offline launch builds a reusable store and validates the schema throughout the migration chain. On the same Mac, six launches apiece in reversed order took a median 10,690.5 ms from spawn to readiness at 3f27bc27 and 11,780.3 ms with the roadmap changes. The slowdown is concentrated in building the template. A cold database open on the roadmap branch spent 2,800 ms in 110 schema validations. Those validations included 237 whole-table column checks taking 946 ms, and 643 individual index checks taking 253 ms. Further column queries repeated the same metadata scan for each specific field.

## What Changes

Batch related column and index metadata reads within each validation pass. Preserve database, table and index identity, version, column order, type, defaults, nullability, encoding, collation and uniqueness checks. Retain fresh validation on the original connection at each boundary. Keep the change only if measurements demonstrate an improvement.

## Benchmarks

The delivery package’s open-time harness measured release builds of the roadmap tree before and after this patch on the same macOS arm64 host. Each build ran three times against fresh private offline demo stores, then three times in reverse order. All 48 opens returned successful replies with the expected engine starts. The table gives the median times from process spawn to readiness in that paired run. Other builds ran concurrently, so compare the columns within this run. The Ubuntu CI budgets are unchanged.

| Metric in milliseconds | Roadmap before | With change |
| --- | ---: | ---: |
| First launch | 13202.7 | 11119.2 |
| Cold existing project | 608.3 | 536.1 |
| Warm reopen | 590.4 | 556.7 |
| New project with a template | 1525.9 | 1375.2 |

## Capabilities

### Modified Capabilities

## Impact

Private migration validation and real-store tests in kuru-memory. No migration, durable format, provider, engine version, installation change or public API change. Existing stores and new templates must pass identical checks.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior

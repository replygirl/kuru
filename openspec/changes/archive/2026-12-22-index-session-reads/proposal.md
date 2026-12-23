# Proposal

## Why

The session catalog can grow with every conversation. Optional filters and a combined aggregate make it hard to tell whether the bundled engine examines every session to page the catalog or assign an order. The same risk applies to public turn and history reads as a session grows.

## What Changes

Exercise the actual bound SQL on a seeded full Dolt database. Keep ordering, continuation revisions, tie handling, recovery, byte budgets and transaction boundaries intact. Change statements or indexes where the engine cannot choose bounded access and add negative controls that would catch a missing index.

## Benchmarks

Count full-table plan nodes per operation using the bundled engine's EXPLAIN PLAN after seeding sessions and turns. Verify ranges, primary or secondary key and order operators. Elapsed time is diagnostic only.

| Metric | Before | After |
| --- | --- | --- |
| Catalog statements using a full table scan | 3 (unfiltered count, page and next order) | 0 |
| Ordered session history page shapes using a TopN over the prefix | 4 | 0 |

The fixture has 256 sessions across both lifecycle states, 1,024 public turns and 1,024 messages. The physical plan now counts all sessions through table metadata, takes the highest keys from three one-row reverse seeks for the next order and narrows each page by a lifecycle and recency range. The final mixed-direction sort includes ties at the boundary. Filtered counts still count the exact matching prefix. Measurements cover access paths, not a promised wall-clock speedup.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. Preserve observable behavior.

## Impact

The private statements, migrations if necessary, and real-engine fixtures in `packages/kuru-memory`. No new commands, dependencies, public record fields, account settings or release steps.

## Surfaces

- [ ] interactive — same visible catalog and exact continuation
- [ ] deploy — no CI topology or packaging changes
- [x] integration — packaged full Dolt query plans and existing database indexes
- [ ] agent-behavior — no prompt or routing changes

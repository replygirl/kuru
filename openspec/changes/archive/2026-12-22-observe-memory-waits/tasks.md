# Tasks

## 1. Startup and service lifetime

- [x] 1.1 Carry private starter lifetime through native process launch and release. Verify actual EOF and independent child cleanup with a native fixture.
- [x] 1.2 End the empty pre-handoff wait on departure. Verify a competing attachment survives, accepted work drains, old arguments parse and silent starts still end.

## 2. Actor and dream completion

- [x] 2.1 Remove aggregate dream acquisition deadlines. Verify controlled long contention, independent conversation writes, cancellation and checked release.
- [x] 2.2 Await actor settlement across both recovery paths. Verify delayed acknowledgements, driver ownership and journal reconciliation in runtime tests.

## 3. Inventory and integration

- [x] 3.1 Document the changed waits and inventory shipped duration sites with named conditions, exclusions and follow-up probes. Verify coverage against repository search and source review.
- [x] 3.2 Run affected static checks, native fixtures, docs and cospec. Update the evidence ledger with results and unrun checks.

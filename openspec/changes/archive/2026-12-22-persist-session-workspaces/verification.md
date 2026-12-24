# Verification

## 1. Existing history survives the migration [critical]

- [x] 1.1 @integration (agent) Upgrade a real schema 10 catalog and export an earlier revision -> session_workspace_upgrade_preserves_historical_catalog_and_interrupted_ddl compared the full exported v1 record on schema 10 and 11, preserved its removed state, generation and order, and proved a second open left the durable snapshot unchanged.
- [x] 1.2 @integration (agent) Run migration recovery and exact-shape regressions on the bundled engine -> The same macOS Dolt fixture recovered after ALTER without a publication receipt. Migration, publication, historical classification and template checks passed including dirty attempts and newer schema refusal.

## 2. A session retains its own origin [critical]

- [x] 2.1 @integration (agent) Create and fork in checked project views through the managed owner and reread on disk -> managed_fork_lost_reply_recovers_one_atomic_child_and_candidate_stays_isolated read the source and one child after a cancelled accepted reply, with the source checkout, linked destination and settled transcript prefix intact.
- [x] 2.2 @integration (agent) Attempt a foreign or replaced workspace and stale driver selection -> The owner fixture refused a foreign project and a changed Git record at the same revision. Selecting a catalog with a substituted origin left the old driver proof intact.
- [x] 2.3 @unit (agent) Check record format, typed wire snapshot and operation classification -> Reviewed the 2.5 to 2.6 pin diff. Only workspace_origin was added to create, fork and the four catalog-bearing selection samples. The unblessed protocol snapshot, classification tests and both catalog formats passed, including absent, malformed and inconsistent origins.

## 3. Delivery checks

- [x] 3.1 @regression (agent) Run scoped static checks, docs and Cospec validation -> Local macOS focused memory run passed 64 tests. Two ignored measurement-only probes were left off. Memory host and Windows-target lint, memory and TUI typechecks, format checks, repository metadata, docs build/links and Cospec managed drift passed. Native Linux/Windows behavior and combined coverage remain CI work.

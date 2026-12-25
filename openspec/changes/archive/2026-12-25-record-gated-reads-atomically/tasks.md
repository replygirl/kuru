# Tasks

## 1. Record each gate caller and its context as one step

- [x] 1.1 Measure the gate in `packages/kuru-connectors/src/tools/parallel.rs` before the change and verify that a waiter can return with one context when two callers entered.
- [x] 1.2 Derive the entered count from the recorded contexts under their lock, keep the check for unexpected callers, and verify with the same measurement that every return has both contexts.
- [x] 1.3 Add the connector test for that rule and verify it fails on the old gate and passes on the new one.
- [x] 1.4 Run the unchanged overlap test and the other gate users in `kuru-runtime`, plus formatting and lint for the host and Windows target, and verify they pass. The archive commit follows this one.

## Evidence

The failed assertion can only run after the gate counted both callers with
nothing released, so the two reads did overlap in job 159902531014. The gate
file is unchanged between 2c36e67cd and 378f9491e. In 15 earlier main runs from
ba9fe561e to 2c36e67cd the overlap test ran on all four hosts and passed.

All local runs were on Apple silicon macOS while other builds kept the load
average above 100.

- Unfixed gate: a waiter returned with one context in 76, 48 and 62 of three
  60,000-round measurements. The new connector test failed 12 of 13 runs.
- Fixed gate: the new connector test passed 60 of 60 runs, 5,000 rounds each.
- `authorized_native_reads_overlap_but_feed_results_back_in_provider_order`,
  unchanged, passed 40 of 40 runs. It was not repeated on the unfixed gate; the
  measurement above isolates the same code without a store.
- All eight `kuru-runtime` gate users, the terminal's held file-change test and
  the full connector suite (404) passed. Connector lint passed for the host and
  the Windows target.

Linux and native Windows runs are left to the pull request.

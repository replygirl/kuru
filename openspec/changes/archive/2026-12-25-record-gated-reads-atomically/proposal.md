# Proposal

## Why

`tests::authorized_native_reads_overlap_but_feed_results_back_in_provider_order` failed on 378f9491e (run 51725488625, job 159902531014) with one recorded caller where it expected two. The reads did overlap. `ParallelReadTestGate::enter` counts a caller first and records its context second, on a blocking-pool thread. A test that wakes between those steps sees the expected count and an incomplete list. The order dates from #78.

## What Changes

- `packages/kuru-connectors/src/tools/parallel.rs`: the test gate keeps only the recorded contexts. Their number is the entered count, read and written under one lock, so a waiter that sees every caller also sees every context. The gate still rejects more callers than expected.
- The same file gains a test that enters the gate from two blocking workers many times and checks both contexts on every return.

The overlap test and its assertions stay as they are.

## Impact

Test support only. Every `ParallelReadTestGate` user gets the corrected order, including the file-change gate used by the runtime and terminal suites. Production admission, dispatch and execution do not change. The new test adds a few seconds to the connector suite.

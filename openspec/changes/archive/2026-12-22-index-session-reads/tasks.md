# Tasks

## 1. Baseline

- [x] 1.1 Share the existing test-only Dolt plan reader. Seed many sessions and turns, including active and removed sessions, and record the actual baseline for listing, continuation, lookup, history and next order.

## 2. Indexed access

- [x] 2.1 Correct each unindexed statement without changing transaction, response or cursor semantics. Test ties, filtering, pagination and exact record lookup.
- [x] 2.2 Require the right plan nodes and constrained access. Drop a required index in an isolated fixture and demonstrate the guard fails.
- [x] 2.3 Rerun the benchmark and record before and after observations. Run relevant native memory tests, formatting, lint and strict change checks. Record the status of other native hosts.

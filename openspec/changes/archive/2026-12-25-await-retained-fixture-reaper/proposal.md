# Proposal

## Why

`retained_fixture_is_deleted_only_after_drop_reaps_the_supervisor` failed on Windows at 0a12ca4a5 with "Access is denied. (os error 5)" (run 51781913988, job 160083699897). It failed the same way on 2026-10-06 at e0885b0f (run 37465099569). #241 added diagnostics then and recorded the cause as unknown.

The test polls `Path::try_exists` while the reaper thread deletes the directory. On Windows, Rust 1.99.0 deletes a directory by marking it deleted and then closing the handle. Until that handle closes, opening the path is refused with error 5, which `try_exists` returns as an error. A poll that lands there fails a deletion that is succeeding.

## What Changes

- `packages/kuru-memory/src/test_support/engine_ledger.rs` and `test_support.rs`: add `await_dropped_owners`, which waits for the report that a dropped owner's reaper already sends once the supervisor has exited and the retained directory is released. A test proves that the wait ends only at that report.
- `packages/kuru-memory/tests/server_lifecycle.rs`: both tests that hand a directory to the reaper wait for that report, then check once that the directory is gone. The path poll stays only in a Unix test that watches another process. A Windows test holds a directory partway through deletion and shows the refused observation.
- `docs/development.md`: say how a test observes a directory the reaper removes.

## Impact

Test support, tests and contributor documentation only. The product's reaper, deletion order and budgets do not change.

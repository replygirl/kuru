# Tasks

## 1. Observe a retained directory's removal after it has finished

- [x] 1.1 Establish the failure rate and first occurrence from main's CI logs, and verify from the pinned standard library and the test's own path which operation returns error 5.
- [x] 1.2 Add `await_dropped_owners` over the reaper's existing report, and verify with a ledger test that it stays pending until the report, keeps the report for the ledger, and refuses a root where no owner was dropped or a reaper that ended without reporting.
- [x] 1.3 Use it in both `packages/kuru-memory/tests/server_lifecycle.rs` tests that retain a directory, check the directory once afterwards, and verify both pass repeatedly on the host.
- [x] 1.4 Add the Windows test for a directory partway through deletion, and check that the pull request runs it on native Windows.
- [x] 1.5 Document the wait in `docs/development.md` and verify formatting, the documentation check, and memory lint for the host and Windows target. The archive commit follows this one.

## Evidence

In the logs of 90 main CI runs since 2026-10-04, the retained-directory test
failed in 2 of 86 Windows x64 runs and none of 87 Windows ARM runs. It never
failed on Linux or macOS. Both failures report error 5: e0885b0f on 2026-10-06
and 0a12ca4a5 on 2026-12-25.

The publication lock added in #437 is not involved. The test opens a `Server`,
not a `MemoryStore`, `server.rs` never takes that lock, and the first failure is
older than the lock.

- In Rust 1.99.0, `try_exists` on Windows opens the path and returns error 5 as
  an error. `remove_dir_all` marks a directory deleted and then closes the
  handle. The failing call in the CI log is that observation. That it landed
  between those two steps is inferred.
- #241 tested an unrelated handle held open during the deletion, which does not
  delay it. The handle that performs the deletion does.
- The reaper releases its retained directory before it reports, because
  `observe_supervisor` owns the directory and returns first.

On Apple silicon macOS the two tests that retain a directory passed 60 of 60
repetitions with the single check. The ledger tests, the whole
`server_lifecycle` file, the selected source guards, the documentation check,
and memory lint for the host and Windows target passed.

The Windows refusal test and the changed Windows path run only on native
Windows, in the pull request.

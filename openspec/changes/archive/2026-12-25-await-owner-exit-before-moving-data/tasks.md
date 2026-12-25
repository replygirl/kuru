# Tasks

## 1. Wait for the owner's exit before moving a data root

- [x] 1.1 List what the owner can hold between its lock release and its exit, and verify from the code that none of it lies in the store directory.
- [x] 1.2 Add the test in `packages/kuru-memory/src/service.rs` that holds an unlocked but open owner lock and expects the Windows refusal, verify the shared steps on the host, and check that the pull request runs it on native Windows.
- [x] 1.3 In `apps/kuru-tui/tests/cli.rs`, run each group of source commands through a retained owner and wait for its exit before the move, and verify that the unchanged assertions pass repeatedly on the host.
- [x] 1.4 Describe the lock's scope and the exit signal in `test_support.rs` and `docs/development.md`, and verify formatting, the documentation check, and lint for the host and Windows target. The archive commit follows this one.

## Evidence

What a closing owner can hold after its lock is released, read from the code:

- The Dolt supervisor's exit status is awaited before the release
  (`finish_owner`), and the closed store keeps paths, not open files.
- `ServiceLock::release` unlocks, then closes the lock file and its directory
  handles. These lie under `memory/locks`, outside the store directory.
- A gated open timeline may still be written beside the endpoint, as the
  `project-memory-owner` spec allows. This test does not enable it.

The window has not been seen to fail. In the CI logs of 77 executions before
this change the test passed, 36 of them on Windows. The new lock test holds the
state between the two operations by hand. It shows what Windows does in that
state, not how often a real owner is caught in it.

Local runs were on Apple silicon macOS with the load average above 100:

- The backup test passed 12 of 12 repetitions with the retained owners.
- The new lock test, ten related memory tests and five related command-line
  tests passed. On macOS the lock test expects the data root to move.
- The documentation check passed, and so did lint for the application and the
  memory package on the host and the Windows target.

The refusal with error 5 can only run on native Windows, in the pull request.

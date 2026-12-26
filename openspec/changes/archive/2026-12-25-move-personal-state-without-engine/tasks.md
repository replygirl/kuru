# Tasks

## 1. Move the personal state without its engine cache

- [x] 1.1 Measure the failing sequence on native Windows and verify which process holds what when the move is refused.
- [x] 1.2 In `apps/kuru-tui/tests/support/personal_memory.rs`, move every data-root entry except `tools` while the extracted engine is held open, name the step and paths of a refused move, and verify that the unchanged assertions pass repeatedly on the host.
- [x] 1.3 Run formatting and application lint for the host and Windows target, and check that the pull request selects the test on native Windows. The archive commit follows this one.

## Evidence

Native Windows measurement, run 51889534871, on a throwaway branch:

- The failing sequence completed 20 rounds before the job's time limit, and the
  move was refused once with error 5. The memory owner had already exited. The
  only file open under the data root was `tools\dolt\...\dolt.exe`, held by
  `provjobd.exe`. The move succeeded 1.9 seconds later. No public documentation
  for that process was found.
- Thirty project and thirty personal owners were timed from their lock release.
  The move was refused at once for none of the project owners and 19 of the
  personal ones, whose working directory lies inside the data root. It always
  worked once the owner had exited. In all 20 rounds the owner had exited
  before the move, so this did not cause the failure.

Before this change the test failed once in 27 Windows CI runs. That failure's
log names no step or handle, so it cannot be tied to the same process.

On Apple silicon macOS, with the load average near 150, both personal memory
command-line tests passed 10 of 10 repetitions. macOS allows the old move, so
those runs check the unchanged assertions, not the refusal. Application lint
passed for the Windows target. The host lint runs in the push hook, and the
native Windows run in the pull request.

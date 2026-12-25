# Tasks

## 1. Separate a delivered response from the end of the connection

- [x] 1.1 Reproduce a client reset between the complete response and the server's TLS close in a loopback test in `apps/kuru-tui/tests/support/online_doctor.rs`, and verify that the current closing step reports an error for it.
- [x] 1.2 In `apps/kuru-tui/tests/support/notice_https.rs`, record write and flush failures as response failures, accept a connection the client already closed, keep recording other closing errors, and verify each case with the new tests.
- [x] 1.3 Let accepted connections end before the fixture returns its failure list, and verify that both online doctor tests and the terminal notice tests still finish and pass.
- [x] 1.4 Run formatting and lint for the host and Windows target, check that the pull request selects the failed doctor test on every host, and verify the results. Native Windows execution runs in the pull request. The archive commit follows this one.

## Evidence

The notice client, the doctor, this fixture and Cargo.lock are unchanged
between 2c36e67cd and 378f9491e. In six earlier main runs from f8ad30003 to
2c36e67cd the failed doctor test ran on all four hosts and passed.

Local runs were on Apple silicon macOS.

- With the old closing step, both new tests failed. The real TLS case reported
  `TLS shutdown: Broken pipe (os error 32)`, the macOS form of the Windows
  reset in the failed job.
- With the change, both new tests passed 200 of 200 runs, and both online doctor
  tests passed 10 of 10 runs. The full doctor file passed 12 of 12 tests.
- The three terminal notice tests passed with the shared fixture.
- App lint passed for the host and the Windows target.
- The local pull request plan first missed the failed doctor test, because the
  selector could not follow the ambiguous name `start`. Reading the list from
  the closed fixture selects both online doctor tests and all notice tests,
  including the two Windows console ones.

The reset order on the failed Windows job is inferred from the code. The new
real TLS test forces that order, and its native Windows run is left to the pull
request.

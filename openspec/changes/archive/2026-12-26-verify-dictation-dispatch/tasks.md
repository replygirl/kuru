# Tasks

## 1. Dispatch

- [x] 1.1 Reproduce stale-login retry, fixed startup cutoff and discarded multiline replies with failing loopback cases.
- [x] 1.2 Check each actual upload against its original sign-in and verify both refusal and same-login rotation using observed requests.
- [x] 1.3 Stream bounded replayable request pieces, renew on transport progress and verify prolonged progress, stalls, cancellation and response handling.
- [x] 1.4 Normalize safe hosted separators and prove unsafe controls still fail without exposing text.

## 2. Guidance and checks

- [x] 2.1 Update speech behavior and verify with connector Clippy, type checking, static checks and the docs build.

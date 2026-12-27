# Tasks

## 1. Account for a cancelled stream

- [x] 1.1 Add a deterministic managed reply regression covering cancellation during usage observation. Show the failure before the production change and success after it.
- [x] 1.2 Retain and drain the existing observation when collection ends. Exercise both ordinary and passive inference and verify usage, continued client authority and absence of a cancelled result.

## 2. Exercise the complete flow

- [x] 2.1 Verify terminal cancellation and recovery with a local issuer and run the relevant accounting, cancellation, lint and formatting checks. Include the archived record in the local fix commit.

# Tasks

## 1. Private state

- [x] 1.1 Persist the bounded policy and immutable receipts, with two-accessor and interruption fixtures.
- [x] 1.2 Exercise publication and recovery failures under the dispatch and gateway locks.

## 2. Local decisions

- [x] 2.1 Implement and document personal limits, inspection and withdrawal. Check actual CLI behavior in two profiles and isolated cleanup failures.
- [x] 2.2 Wire the same withdrawal policy to the terminal, document it and exercise the busy path through a real PTY.

## 3. Receiver

- [x] 3.1 Process and document authenticated off requests and prove sender, scope and freshness checks under the gateway lock.
- [x] 3.2 Run neighboring command and gateway regressions and scoped static and documentation checks. The archive commit follows this one

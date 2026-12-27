# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) List an isolated gateway with a held lock, healthy history and damaged history -> The macOS listing test observed busy while the lock was held, normal access after release and blocked dispatch with readable invitations after damaging the delivery record. The Unix gateway administration fixture passed with the terminal target. Docs and local link checks passed.
- [x] 1.2 @unit (agent) Check the unit-test credential boundary and malformed input -> The malformed-input and account-name unit test passed. The unit implementation selects the synthetic credential service. Native rotation was not exercised locally.

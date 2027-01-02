# Tasks

## 1. Isolated checkpoint

- [x] 1.1 Exercise the ignored workflow checkpoint from `campaign/tests.rs` in a cleared environment. Verify that an untrusted dispatch creates no trial and that a trusted 50-case run with synthetic receipts emits smoke, regression and done. Run the connector checks and formatting. The archive commit follows this one.

## Evidence

- The isolated test passed in 0.78 seconds. The four invalid dispatches issued no stage. Two sets of matching synthetic receipts advanced a valid run through smoke and regression to done. No development record was present.
- Connector lint, code formatting and the full connector test task passed on macOS with 795 tests and nine opt-in tests ignored. Paid evaluations are unnecessary for this keyless check. Ubuntu verification runs on the PR.

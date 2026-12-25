# Tasks

## 1. Settle closes that race the worker's exit

- [x] 1.1 Add a regression in `packages/kuru-connectors/src/rpc.rs` that queues closes while the worker's channel retires, and verify it fails while the exit only drops its receiver.
- [x] 1.2 Release every accepted command after the worker returns and when its runtime cannot start, and verify the regression passes with the existing close, hold and cleanup tests.

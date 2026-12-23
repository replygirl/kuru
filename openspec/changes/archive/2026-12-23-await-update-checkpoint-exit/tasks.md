# Tasks

## 1. Observe checkpoint exit

- [x] 1.1 Correct the single observation in `packages/kuru-delivery/tests/update_trace.rs` and exercise interruption at preparation, publication and cleanup repeatedly with the native child.
- [x] 1.2 Check trace parsing, recovery evidence, formatting, lint and specification gates without weakening any original assertions.

## Evidence

The original full delivery run on macOS observed `NotExited` after the single poll. The native interruption test passed ten consecutive runs with the bounded loop, recovering all three durable checkpoints each time. All three helper trace parsing cases, delivery lint, formatting, strict validation and managed drift checks passed. Native Linux runs with CI.

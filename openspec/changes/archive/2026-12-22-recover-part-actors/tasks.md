# Tasks

## 1. Runtime

- [x] 1.1 Stage a held-provider fixture against one real embedded project and prove two concurrent sessions repeatedly reach their own parallel limit across mixed turns.
- [x] 1.2 Implement per-identity worker replacement and cleanup with a three-replacement limit and no redispatch. Verify crash, history, usage, exhaustion, topology, aborted work, owner loss and shutdown behavior.
- [x] 1.3 Connect typed stall evidence to replacement and prove progress, cancellation and queued work stay distinct under controlled timing.

## 2. Presentation and verification

- [x] 2.1 Add lifecycle events, terminal and headless presentation and verify projected event replay, readable terminal output and safe status fields.
- [x] 2.2 Document recovery behavior, limits and notices, then run docs build and content checks.
- [x] 2.3 Exercise the affected packages together, record evidence and outstanding native CI, validate and archive the change.

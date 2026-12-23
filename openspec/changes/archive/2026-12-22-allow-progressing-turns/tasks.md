# Tasks

## 1. Provider and runtime lifetime

- [x] 1.1 Limit the Responses deadline to startup and verify an active HTTP stream, a silent stream, catalog and retry behavior.
- [x] 1.2 Keep runtime silence detection and verify long turn and compaction events, observer behavior and explicit cancellation under controlled time.

## 2. Inbound A2A

- [x] 2.1 Remove the elapsed turn cap and verify an inbound turn that returns its answer past the previous total.
- [x] 2.2 Propagate caller cancellation while owning cleanup and verify a dropped handler, a real loopback disconnect and abandoned queued work.

## 3. Documentation and acceptance

- [x] 3.1 Publish startup, silence and A2A lifetime rules and verify the built public site and links.
- [x] 3.2 Record observed results across the affected packages and validate the completed change.

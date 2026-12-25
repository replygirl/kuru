# Verification

## 1. Protocol [critical]

- [x] 1.1 @e2e (agent) drive the real binary with handshake and self-describing clients -> Two real macOS child clients negotiated independently. The legacy client initialized, the self-describing client discovered, both listed and invoked pool_state and decoded the bounded public fields. Each recovered on the same pipe after requesting an unknown version.
- [x] 1.2 @integration (agent) send unsupported, missing, mixed and malformed revisions and bad argument shapes -> Both client forms returned -32022 with the unsupported request and supported versions. Connector cases also rejected missing metadata, inconsistent forms, invalid IDs, wrong argument shapes, malformed frames, duplicate and busy calls. A failing handler leaked no internal detail and an oversized reply stayed within one frame.
- [x] 1.3 @runtime (agent) disconnect or cancel during an active fixture call -> The synchronized active-call fixture signaled cancellation, reader EOF and shutdown independently. Each counted exactly one drained handler before returning. The cancel case kept ping working.

## 2. Authority and privacy [critical]

- [x] 2.1 @integration (agent) test allow, deny, unmatched and explicit asks plus stored grants -> The real child refused explicit and unmatched asks. Allow returned membership. Deny hid the tool and refused its name. The connector grant test enforced the checked selector and workspace, and deny beat an existing grant.
- [x] 2.2 @e2e (agent) exercise untrusted project settings and an empty project with no grants -> The child failed startup on untrusted ancestor authority before producing stdout. Both refused requests and an allowed cold read left project memory absent.
- [x] 2.3 @runtime (agent) inspect stored membership alongside private fixture history, notes and credentials -> A seeded Freudian project returned public names, roles, active and retired status and relationship membership. The fixture checked private sentinels were absent and the current revision was unchanged.

## 3. Integration [critical]

- [x] 3.1 @integration (agent) compare parsing, schema and help with the new selector and command -> 17 core permission and schema cases passed. CLI parsing and installed help, man and completion checks passed including separate inbound trust categories.
- [x] 3.2 @equivalence (agent) check static gates, existing client behavior, manuals and docs -> Passed 92 connector cases (including client regressions) and two compiled macOS server clients. The earlier integrated CLI run passed manual, help and selection checks. Host Clippy for core, runtime, connectors and TUI passed, as did Windows-target runtime, connector and TUI lint, repository invariants and the docs build with link and content checks. Native Linux and Windows execution remains for CI.

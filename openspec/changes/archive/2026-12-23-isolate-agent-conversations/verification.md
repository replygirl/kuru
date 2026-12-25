# Verification

## 1. Durable isolation [critical]

- [x] 1.1 @runtime (agent) deliver the same ID in independent contexts, continue each, inspect committed transcripts, reopen and retry -> Pass. Two native listeners used the same message ID in two contexts over managed Dolt. One refused the other's live claim. After shutdown and restart each exact retry returned only its prior answer and each exported transcript contained exactly its own turn. Omitted contexts produced distinct IDs.
- [x] 1.2 @integration (agent) inspect a part-targeted public exchange and try conflicting role, origin, driver and malformed requests -> Pass. The runtime fixture refused a coincident local name both while selected and after switching away. Changed roles and targets, invalid content, unsupported operations and unauthorized requests were refused. The real provider request fixture excluded the prior private summary while the ordinary grant still admitted it.
- [x] 1.3 @runtime (agent) cancel or fail accepted work and inspect the journal before a new turn -> Pass. The in-flight cancellation fixture covered handler abort, socket loss and second shutdown signal. Each left one interruption, refused a possibly dispatched replay and allowed the next message. Existing local journal, dropped-turn and lost-owner checks passed in the 31-case runtime selection.

## 2. Delivery [critical]

- [x] 2.1 @e2e (agent) run native isolated Kuru on loopback, including authenticated outbound calls and process interruption -> Pass on macOS. All 12 server cases and the two focused CLI lifecycle cases passed against isolated stores, including token rejection and real stop signals. After tightening selection, 23 targeted runtime cases passed including both intervening catalog/state races and the part-to-root redirect, then the native two-listener restart test passed again with ordinary continuation and fork guidance.
- [x] 2.2 @regression (agent) check docs, host and target code quality, strict specs, archive and managed drift -> Pass locally. Rust formatting, core Clippy and typecheck, runtime and TUI host and Windows-target Clippy and host typechecks, and docs build and local link/content checks passed. Strict validation, archive and managed drift are the final delivery gate. Native Linux and Windows execution and instrumented coverage remain CI work. Live credentials were not used.

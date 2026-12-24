# Verification

## 1. Declaration [critical]

- [x] 1.1 @integration (agent) round-trip closed, known and open sets with named actions -> 142 core tests passed, including distinct bounds, recorded causes and unchanged built-in seeds through write and read.
- [x] 1.2 @regression (agent) supply private-history joins, unsafe text, invalid origins and conflicting actions -> Core rejection fixtures identify bad origins, text, event collisions and attempts to join histories. No model request or write is needed.

## 2. Live changes [critical]

- [x] 2.1 @integration (agent) form, divide, rename, change role and standing on a real store and reopen -> Native Dolt fixtures formed, divided, renamed and changed standing across reopen, kept a later division through earlier dream undo and preserved unrelated work through reversal.
- [x] 2.2 @eval (agent) request separate contributions and succeed two participants using an instrumented provider -> The fake provider captured only the offered contributions under the recipient’s note grant. Silent, missing, withdrawn and forged contributions and observation replay were checked. Both archived authors returned after reopen and undo.
- [x] 2.3 @regression (agent) exercise conflicting membership, limits, incomplete consent, coverage loss and failed publication -> Real-store tests covered limits, role coverage, conflicting changes, missing consent and loss of the publication reply. The next open observed the complete transaction.
- [x] 2.4 @e2e (agent) inspect, apply and undo from a real terminal -> The macOS PTY test at 80 and 120 columns inspected /units, exercised an unknown event, archived and undid a change. A native ConPTY counterpart awaits Windows CI.
- [x] 2.5 @equivalence (agent) exercise existing profiles, format, lints, documentation and specifications -> All 342 runtime tests passed on the default macOS stack, including request goldens. Core, runtime, terminal host and Windows-target lint, formatting, documentation build and checks, strict validation and managed checks passed. Full three-host checks remain with CI.

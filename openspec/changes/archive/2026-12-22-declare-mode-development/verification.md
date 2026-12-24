# Verification

## 1. Declared and bounded decisions [critical]

- [x] 1.1 @unit (agent) round-trip the declarations and replay a controlled clock, completed turns and finding inputs -> Ten focused core tests passed. The new declaration fixtures reproduced identical stage and plan decisions for the same observations, ignored a backward clock, crossed exactly 90 seconds and refused invalid subjects, proposal bounds, arbitrary text and foreign finding authors.
- [x] 1.2 @integration (agent) run an inactive participant and a malformed declaration against a real store -> The real-Dolt fixtures refused static errors before candidate creation, and inactive members and forged finding sessions before provider work or any change to the captured revision.
- [x] 1.3 @eval (agent) capture finding tools, declared observations and provider inputs through turns and dreams -> Recorded requests offered the tool only to its named author. Turn and dream observations admitted only the declared code. Additional fields, foreign authors and unknown codes failed, and the private marker stayed out of recorded inputs.

## 2. Development lifecycle [critical]

- [x] 2.1 @integration (agent) promote a stage with retirement, reopen and undo after a later conversation -> After reopen, one compensating Dolt revision restored both the prior stage and the retired planner. Later conversation and promoted summaries remained readable.
- [x] 2.2 @integration (agent) exercise a stage-only change, cancellation and candidate reconciliation after unrelated writes -> Cancellation left the live stage untouched. After checked abandonment, a later candidate reconciled an intervening live write without reissuing inference. Undo restored the previous stage and retained that write.
- [x] 2.3 @eval (agent) observe another policy before, during and after the promoted stage -> A test visibility rule removed the actor’s own note from a captured request after promotion and reopen. The note returned to the request after undo.

## 3. Parity and contracts

- [x] 3.1 @equivalence (agent) exercise built-in mode and dream reference fixtures -> All 119 core and 32 focused runtime tests passed, including four-mode prompt and participant fixtures, ordered proposal bounds, scoped summaries, membership and visibility behavior.
- [x] 3.2 @regression (agent) validate scoped lint, formatting, documentation and strict Cospec -> Core and runtime Clippy, Windows-target runtime Clippy, workspace formatting, the docs build and content checks, strict change validation and managed drift all passed.
- [~] 3.3 @runtime (agent) distinguish native checks from cross-target compilation -> defer: macOS ran the native real-store fixtures. Windows and Linux execution remain with native CI.

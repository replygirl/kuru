# Verification

## 1. One time per user admission [critical]

- [x] 1.1 @integration (agent) Exercise managed interruption, retry and settlement including added input -> Managed public-turn lost replies, checkpoint settlement and older safe continuation passed. Assertions compared the same time before and after interruption, correction and completion and confirmed an assistant-only continuation keeps its original link.
- [x] 1.2 @integration (agent) Inspect reopened history, a fork and explicit shell evidence -> A stopped-store copy reopened at the original revision. Its fork retained the exact dated row and undated legacy text. Terminal interruption fork and explicit shell evidence cases passed.

## 2. Read compatibility [critical]

- [x] 2.1 @unit (agent) Decode legacy and damaged envelopes -> Original and additions user entries decoded without times. Unknown SQL and serialized tags, missing or damaged dated envelopes, date overflow and tag mismatches were rejected.
- [x] 2.2 @integration (agent) Round trip the pinned private record and protected store -> Recorded protocol 2.37 with the closed format strings and dated reply. Reran without recording alongside sealed checkpoints and owner reconciliation. All 21 selected memory tests passed serially on macOS after package prefetch.

## 3. Documentation and checks

- [x] 3.1 @regression (agent) Check the clock and legacy history reference against the built documentation and validation guards -> The command reference built with the time field. VitePress, docs format and lint, the built delivery utility’s link and anchor check and repository invariants, Rust formatting and whitespace checks passed. Native Linux and Windows execution and combined static checks remain with the integrated build.

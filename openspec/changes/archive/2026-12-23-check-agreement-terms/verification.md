# Verification

## 1. Typed rule [critical]

- [x] 1.1 @integration (agent) resolve a synthetic agreement and challenge unavailable choices, bad fields and old records -> 203 core cases passed on macOS. The synthetic policy round-trips every kind and rejects incompatible endings and malformed terms. Legacy conflicts omit the new fields and retain ordinary agreement.
- [x] 1.2 @integration (agent) apply competing offers, changed positions, valid closures and corrupted outcomes -> Core agreement fixtures kept conflicting offers unresolved, closed after an individual revision, rejected mismatched or corrupted evidence and verified the new decision revision. Core lint and typecheck passed.

## 2. Current actor work [critical]

- [x] 2.1 @runtime (agent) submit, revise and resume authorized and withheld positions in real stores -> 34 targeted runtime cases passed on macOS with real Dolt stores and scripted providers. Different terms stayed open and a single revision after restart closed only that session. Replay made zero additional provider calls. A non-member, a new session and a withheld contact could not receive the terms. Legacy conflict, joint, event and card cases passed.
- [x] 2.2 @eval (agent) attempt an alternative with no check, a failed check, a stale check and a successful current check -> The same 34 cases include real, missing and competing file reads. A same-batch vote and stale or other-party checks did not settle. The additional 21 opening, work, receipt and shell cases passed. A shell exit of 3 remained unresolved and a zero exit plus a later acknowledgment settled. Both fixture groups used two test threads and the ordinary prepared supervisor. A six-case follow-up repeated all three agreement fixtures and checked automatic compaction, post-summary rows and refusal on mandatory overflow. The oversized read compared the length and SHA-256 of the captured current provider output to the recorded projected receipt, including omission metadata. All passed.

## 3. Compatibility

- [x] 3.1 @regression (agent) inspect the reference and run adjacent behavior, static and managed checks -> `mise run -j1 //packages/kuru-core:lint ::: //packages/kuru-core:typecheck ::: //packages/kuru-runtime:lint ::: //packages/kuru-runtime:typecheck ::: //packages/kuru-runtime:lint:windows ::: format:check ::: docs:check` passed. The core guide records the typed terms and the limit of a practical observation. Public docs, links and anchors passed locally. Strict Cospec validation and the apply gate passed before implementation.


## Scope of verification

Checks ran on macOS with temporary projects, fake providers, ordinary prepared Dolt and real local tools. Windows evidence is a target lint. Native Windows, Linux, workspace coverage and the full integrated suite remain separate CI or integration checks. This increment does not contact a live provider or publish documentation.

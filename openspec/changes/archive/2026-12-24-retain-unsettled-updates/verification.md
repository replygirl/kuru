# Verification

## 1. Contiguous acknowledgements [critical]

- [x] 1.1 @integration (agent) capture a loopback poll while the first update waits for later input -> no higher offset until the later entry and the first one have both settled. Observed real loopback offsets 0, 88, 88, 88 before settlement and 92 only afterwards.
- [x] 1.2 @integration (agent) deliver a full, malformed or changed page and use stale or out-of-order completion IDs -> no unintended progress and a bounded disposition for the caller. The loopback test held eight rows at offset zero. Truncated and changed prefixes blocked repeated reads. Stale nested settlement failed without consuming the answer.

## 2. Recovery [critical]

- [x] 2.1 @integration (agent) simulate a lost response, empty page and restart with a lower ID -> no skipped delivery and no unsafe confirmation. A service error kept the same offset. A restarted client requested zero. An empty confirmation at 92 returned to zero and exposed a new update with ID 2.
- [x] 2.2 @unit (agent) move a test clock backward and through the expiration boundary -> stale confirmations always return to zero. The deterministic clock check kept an offset for 24 hours minus one second and cleared it after 24 hours or a reversal. An outstanding delivery failed closed until settled.

## 3. Integration gates

- [x] 3.1 @integration (agent) check package tests, typecheck, formatting, lint, docs and managed files -> conformance and the operator guide stay aligned. The gateway package passed 29 offline cases, host Clippy and type checking. Formatting, the operator guide build and link checks and managed-file checks passed. Native hosted platforms and coverage stay with CI. The credentials and platform endpoints in these cases were synthetic.

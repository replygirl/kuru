# Verification

## 1. SQL observations [critical]

- [x] 1.1 @runtime (agent) Exercise nested scopes and explicit deadlines on a controlled clock -> Local macOS. The paused-clock pool tests passed across multiple silence intervals, a stalled independent operation, a shorter nested interval, a fixed deadline amid sibling advances and repeated unchanged condition probes.
- [x] 1.2 @integration (agent) Contend a real pool and exercise failed identity and release -> Local macOS, real Dolt. The first run lost diagnostic context on retirement and explicit fixture interruption. Keeping the checkout alive during diagnosis and preserving context at both levels of the retirement wait fixed all three failures. The complete focused rerun passed, including stalled authentication, cancelled return, held session, identity refusal and receipt-preserving release.
- [x] 1.3 @integration (agent) Exercise ordinary, catalog, candidate and usage writes -> Local macOS, real Dolt. The renewed checkout tests passed for mutation, catalog and candidate preflight. All six local reconciliation cases, indexed receipt, rollback, session lifecycle, turn and usage proof fixtures passed, including committed and uncommitted recovery.

## 2. Managed operation progress [critical]

- [x] 2.1 @runtime (agent) Advance an owned worker and stall another request using controlled clocks -> Local macOS. The paused-clock RPC progress and frame fixtures passed. Thousands of writer steps coalesced, an independent silent request expired and invalid or partial replies could not substitute for settlement. A real Dolt write reported its owned worker’s completed SQL steps.
- [x] 2.2 @integration (agent) Run the real service contract, cancellation and receipt fixtures -> Local macOS. Contract, handshake, dispatch cancellation, registered in-flight and lost-reply restart fixtures passed. The new client rejected an older owner. Regenerated and reviewed the protocol pin, only 1.14 to 1.15 changed. Refusing released clients that echo a newer minor requires the coordinated upstream major change before shipping.

## 3. Engineering checks

- [x] 3.1 @regression (agent) Run relevant package checks, both target lints, format, documentation and Cospec -> Local macOS. The focused package test run passed all 69 selected cases using the prepared supervisor. Host and Windows-target package lint, package typecheck, repository formatting, docs build and link checks, managed-file drift check and strict validation passed. Full coverage and native Linux and Windows runs remain CI work. No provider credentials or live accounts used.

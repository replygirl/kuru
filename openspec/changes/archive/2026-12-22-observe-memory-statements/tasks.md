# Tasks

## 1. Local query lifetime

- [x] 1.1 Observe productive SQL steps in the typed pool scope and transaction executor. Verify renewal, nested bounds, stalled waits and explicit deadlines on a controlled clock.
- [x] 1.2 Give checked operations separate inactivity windows and suppress repeated session polls. Verify real pool contention, release and rejected identity.
- [x] 1.3 Apply the same rule to writes and candidate reconciliation. Exercise ordinary, catalog, candidate and usage receipts with real Dolt.

## 2. Private owner lifetime

- [x] 2.1 Carry progress to the exact request from its own worker only. Verify coalesced progress, silence and unrelated traffic on a controlled clock.
- [x] 2.2 Extend the protocol floor, regenerate and review the wire fixture. Verify cancellation and authenticated outcomes with existing fixtures.

## 3. Integration

- [x] 3.1 Document the silence conditions and run the cross-cutting package, docs and Cospec checks. Record evidence and confirm the archive.

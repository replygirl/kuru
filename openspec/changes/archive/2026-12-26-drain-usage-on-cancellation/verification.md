# Verification

## 1. Keep ownership until accounting settles [critical]

- [x] 1.1 @regression (agent) Hold a managed service usage reply after a real write, cancel parallel work and check the returned result and session ledger before and after the fix -> The parallel case at e68c69b40 failed with the managed client’s uncertain-write refusal. With the fix, every part had one unconfirmed attempt. One partial report contributed exactly 17 input tokens. The held inference dropped before reply release and the same client completed a subsequent append.
- [x] 1.2 @integration (agent) Cancel while a completed report for a separate inference is awaiting its reply -> The compact case initially failed with the same refusal. After the fix, cancellation won, 17 reported tokens remained, the usage breakdown showed one unconfirmed attempt and there was no checkpoint. Both macOS regressions passed with explicit service quiescence.

## 2. Preserve ordinary cancellation [critical]

- [x] 2.1 @e2e (agent) Cancel a live request from a real terminal with an isolated issuer and send again -> All four macOS terminal cases passed with isolated issuers. Escape stopped a held subscription request with zero fallback calls. The same terminal handled a later declined alternative and accepted a still-later approved alternative. The question, hosted search and worker cases also passed.
- [x] 2.2 @runtime (agent) Check neighboring accounting and cancellation cases and the affected package's static checks -> 15 adjacent runtime checks passed on macOS, including lost-reply reconciliation without replay, provider failure, silence, accounting and exact retry. Host all-target Clippy for kuru-runtime with all features, workspace formatting and diff checks passed. Platform coverage remains with native CI. The fixtures exercise local issuers only.

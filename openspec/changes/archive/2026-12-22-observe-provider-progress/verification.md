# Verification

## 1. Provider progress [critical]

- [x] 1.1 @regression (agent) advance a controlled clock during real catalog and diagnostic transfers past the old totals -> The loopback tests acknowledge fragments under controlled time. Moving catalog and diagnostic reads survived the old totals and stalled peers timed out.
- [x] 1.2 @integration (agent) exercise real retryable rejections, positive quota failures and partial results -> 138 focused connector cases passed, including a 700-second retry minimum, 429 quota code, credentials, bounded sends, cancellation and terminal stream handling.
- [x] 1.3 @runtime (agent) keep an actor in a scheduled retry beyond one idle period and cancel during pacing -> All five runtime completion-window tests passed, including paced retry cancellation, resumption and subsequent silence with a controlled clock.
- [x] 1.4 @integration (agent) exercise the subscription canary with isolated credentials and controlled transfer timing -> The local subscription fixture completed both observation stages beyond the old 90-second cutoff. No live account was used.
- [x] 1.5 @e2e (agent) run the CLI canary through isolated compatible and inconclusive fixtures -> All four CLI canary cases passed on macOS with isolated transport and account fixtures.

## 2. Engineering checks

- [x] 2.1 @regression (agent) run connector and runtime checks, host and Windows lint, docs, format and Cospec -> Both connector and runtime Clippy checks passed on the host and for x86_64-pc-windows-msvc. Format, public docs build and links, and Cospec validation passed. Other native runs and workspace coverage remain for CI.

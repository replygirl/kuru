# Verification

## 1. Runtime admission [critical]

- [x] 1.1 @integration (agent) exercise the router through authenticated calls, with one worker held and another request queued, plus disconnect and progressing-turn coverage -> 13 focused A2A runtime tests passed twice on macOS. In the final run the held provider stayed live through refusals of both a queued request and a queued part-card fetch, then observed one cancellation and a settled interruption. Handler abort, raw socket disconnect, exact retry, a progressing turn over ten simulated minutes, authorization and prompt validation passed.

## 2. Native server [critical]

- [x] 2.1 @runtime (agent) check readiness and both normal and failed startup paths with an isolated server -> The isolated CLI startup test passed. A short fake bearer or forbidden bind failed without announcing readiness, followed by normal cleanup. The authenticated CLI round-trip started only after signal registration and ended cleanly.
- [x] 2.2 @e2e (agent) send interrupt, terminate and hangup to the CLI while idle and with an admitted local turn, then send a second signal during a drain -> Three native macOS integration cases passed across nine server processes. Every Unix signal ended an idle server even with an acknowledged, incomplete authenticated body and let an admitted turn complete after the listener closed. Repeated TERM and HUP followed by INT interrupted the gated worker and returned a cancellation. The initial run saw a probe reset during listener closure. The final probe retries backlog resets and still requires a fresh connection refusal.

## 3. Delivery

- [x] 3.1 @regression (agent) verify native package checks, documentation and Cospec records -> Formatting, macOS and Windows-target Clippy, typechecking for the runtime and app, public docs build and links/content checks passed. Operator docs cover both signal stages. Native Linux and Windows, instrumented coverage and live providers were outside this macOS pass. The existing Windows process-group break fixture remains enabled.

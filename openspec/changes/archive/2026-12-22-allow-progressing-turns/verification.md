# Verification

## 1. Long completions [critical]

- [x] 1.1 @integration (agent) send an active Responses stream past the old total under controlled time -> The macOS connector fixture progressing_http_stream_outlasts_startup_on_both_routes observed all five deltas and the complete answer after 750 simulated seconds on real loopback API-key and subscription HTTP streams.
- [x] 1.2 @regression (agent) exercise genuine silence, failed starts, catalogs, retries, credential rotation and partial responses -> All 99 provider and retry tests passed locally with mise run //packages/kuru-connectors:test -- -- providers:: retry::. The silent socket closed with ProviderSilence. Startup, catalog isolation, error reads, partial cancellation, send bounds and credential rotation checks passed with isolated fake credentials.
- [x] 1.3 @eval (agent) drive turn and compaction calls through long progress, cancellation, observer delays and silence -> All 11 selected runtime tests passed on macOS with mise run //packages/kuru-runtime:test -- -- completion_window_tests actor_recovery_tests provider_cancellation_is_durable. Both model call types completed after 750 simulated seconds with all events, retained typed silence and cancellation, and preserved slow observer accounting and failures.

## 2. Inbound A2A [critical]

- [x] 2.1 @integration (agent) drive a progressing A2A turn beyond the old limit under controlled time -> The A2A long-turn fixture advanced time between five provider events. The original authenticated request returned its answer with the correct JSON-RPC ID past 750 simulated seconds. An exact duplicate reused that answer with one speaking invocation across both requests.
- [x] 2.2 @integration (agent) abort an HTTP handler, disconnect a real loopback caller, cancel while queued and signal shutdown -> Both a2a_lifetime fixtures passed again with the strengthened ordering checks. Real TCP disconnect settled the interrupted turn before server shutdown. Aborting a handler and signalling an interrupt also dropped the pending provider once, stored one interruption, refused uncertain replay and allowed the next call. A dropped queued caller left the active response intact. The prepared native app server binary tests passed 8 of 8, including authenticated routing and SIGINT shutdown.
- [x] 2.3 @regression (agent) exercise protocol validation and idempotency -> All 25 tests selected by mise run //packages/kuru-runtime:test -- -- a2a_ every_async_test_runs_its_body_in_the_closing_scope completion_window_tests actor_recovery_tests provider_cancellation_is_durable passed on macOS, including malformed and unauthorized requests, peer addressing, idempotency, permissions and actor recovery.
- [~] 2.4 @regression (agent) exercise native CI and coverage checks -> defer: Linux and Windows execution and combined workspace coverage run in CI. Local verification used native macOS with isolated credentials, controlled time and real loopback sockets and Dolt. No live account request was needed for this timing change.

## 3. References and quality

- [x] 3.1 @regression (agent) validate the references, formatting and affected packages -> mise run format:check, the connector and runtime package lint tasks and mise run docs:check passed. The site build verified public content, links and anchors. The scoped strict Cospec validation passed.

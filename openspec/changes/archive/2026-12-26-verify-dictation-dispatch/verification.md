# Verification

## 1. Transcription integrity [critical]

- [x] 1.1 @regression (agent) Delay loopback headers beyond the catalog window and test a silent request -> progressing work can complete and missing progress still fails
- [x] 1.2 @regression (agent) Replace the credential fixture before retry of a refused upload -> exactly one request is observed and no draft is accepted
- [x] 1.3 @regression (agent) Return multiline and tabbed draft text plus unsafe controls -> an editable line survives with safe spaces and unsafe controls are rejected
- [x] 1.4 @runtime (agent) Advance time through multiple bounded upload steps and then with no progress -> only steps that consume request data renew the wait
- [x] 1.5 @integration (agent) Run the subscription dictation group against synthetic recordings -> the same WAV survives authorized rotation and cancellation, redirection, credential replacement and unusable results remain safe

- [x] 1.6 @e2e (agent) Bind a synthetic subscription, submit a recording through the public transcription entry and inspect the returned draft and every loopback request -> only transcription is called, text is a single editable line and no conversation is sent

## 2. Build and docs

- [x] 2.1 @integration (agent) Check the connector with host and Windows Clippy, type checking, formatting, tooling and documentation -> scoped checks pass

## Evidence

On macOS arm64 the original `mise exec -- cargo test --locked -p kuru-connectors --all-features --lib dictation` with the new loopback tests gave six passes and three failures. The client attempted a second upload after same-account relogin and a 503. It also rejected both a valid response delayed for 61 simulated seconds and a valid multiline draft.

After the fix, ten dictation cases passed. The paused clock drove three separate body reads across more than two startup intervals. A stalled reader stopped after one piece. A silent peer saw the connection close after the header silence interval. Valid CR, LF, CRLF and tabs returned one line through the public subscription call, and both embedded escape and leading vertical tab were refused. All observed requests in that test targeted transcription.

The final expanded group of 15 passed with the same Cargo command using `--lib -- dictation subscription_completion_and_catalog_retry_explicit_rejections progressing_http_stream_outlasts_startup_on_both_routes canary_allows_a_catalog_advancing_past_the_former_total_but_reports_a_stall repeated_401_and_partial_stream_errors_do_not_retry_or_leak_tokens`. A 429 replay delivered the identical multipart recording with exact length and the original account. Explicit rotation still worked while a changed login stopped before a second connection. No real microphone or subscription was used. The fixture does not establish which whitespace is common in live service replies.

For the locked `kuru-connectors` package, host Clippy and Windows x64 MSVC Clippy with warnings denied and host type checking passed with all features and targets. Windows used the repository's lint-only native tool shims. `mise run lint:tooling ::: format:code ::: docs:check ::: cospec:managed:check` passed. Native Linux and Windows runtime checks remain for CI.

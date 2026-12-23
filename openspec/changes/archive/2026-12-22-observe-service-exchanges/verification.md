# Verification

## 1. Native election and maintenance [critical]

- [x] 1.1 @integration (agent) Hold the start lock through part of the interval on a paused clock and keep the owner held -> macOS `winning_election_starts_one_owner_wait_even_for_inspection` held actual native election and owner locks for a half interval followed by a full owner window on a paused clock. Both startup and read-only inspection refused with their own diagnostics. The original owner remained verified.
- [x] 1.2 @integration (agent) Advance through maintenance election and a retiring service -> macOS `accepted_retirement_starts_one_release_wait_without_conveying_authority` and `purge_refuses_a_live_service_owner_before_writing_intent` passed with held native locks and paused intervals. The first observed an authenticated retirement reply and still waited for verified owner release. Maintenance also passed active-client refusal, idle retirement, queued connect and peer closure diagnostics.

## 2. Authenticated transport [critical]

- [x] 2.1 @runtime (agent) Advance a paused clock while transferring a complete typed request and reply through limited buffers -> macOS `authenticated_transfers_outlive_their_silence_window` waited two full intervals before sending, then relayed the typed request and correlated reply through a 3-byte duplex stream on a paused clock. Both transfers exceeded one interval and preserved the exact request and admission guard.
- [x] 2.2 @runtime (agent) Stall a partial read, write, proof or memory permit -> macOS `stalled_or_invalid_operation_frames_release_admission`, `bounded_frames_round_trip_and_reject_oversize_before_payload` and `partial_proof_cannot_renew_a_private_handshake` passed. Header, payload, admission, blocked writes and incomplete proof expired, invalid sizes and EOF failed, and no permit leaked.
- [x] 2.3 @integration (agent) Exercise owner authentication, cancellation replacement and correlated replies -> macOS `native_listener_authenticates_before_any_operation`, both handshake checks, all three RPC progress checks and the cancellation, refused-replacement and registered in-flight write regressions passed. No duplicate dispatch or false absence surfaced.

## 3. Engineering checks

- [x] 3.1 @regression (agent) Run host and Windows-target memory checks, formatting, public documentation and strict Cospec -> Local macOS `mise run //packages/kuru-memory:test` passed 26 focused tests. Memory host and Windows-target lint, typecheck, root formatting, docs build and public link/content checks, Cospec managed check, strict validation and `git diff --check` passed. Native Linux/Windows execution and full instrumented coverage remain CI work. No live account or publication was needed.
- [x] 3.2 @regression (agent) Check the open-time harness against the service and starter departure fixture -> The local `open_time::tests::product_budgets_match_their_sources` pin passed under `mise exec -- cargo test -p kuru-delivery --features tooling --locked --lib` with the same 345 s command and 62 s retirement backstops. The earlier native `losing_the_starter_pipe_retires_only_an_empty_native_owner` fixture passed on this branch’s starter-lifetime base with a 300 s silence fallback, observing real release while another attached client stayed usable.

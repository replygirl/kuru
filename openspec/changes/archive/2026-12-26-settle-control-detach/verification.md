# Verification

## 1. Relay completion [critical]

- [x] 1.1 @regression (agent) Hold host output open across client EOF after forwarding an explicit detach response and observe the number of requests before and after the repair -> The framed relay regression failed before the fix with `second detach after receipt`. With the host still held open it now delivers the same receipt, closes the request writer and returns success. Passed at the ordinary test stack size.
- [x] 1.2 @integration (agent) Verify native control host, relay, ordinary EOF, active work and reconnect behavior with isolated real subprocesses -> Two native macOS CLI cases passed with an isolated managed supervisor, `control_host_and_relay_share_one_ordered_public_turn` and `control_reconnect_and_last_disconnect_leave_admitted_work_owned`. They exercise ordinary EOF, explicit detach, host ordering and reconnect while admitted work finishes. No live account or other OS was used.
- [x] 1.3 @integration (agent) Check targeted application lint and formatting -> Passed `mise exec -- cargo fmt -p kuru -- --check` and the locked application library and CLI host Clippy check with all features, no dependencies and warnings denied.

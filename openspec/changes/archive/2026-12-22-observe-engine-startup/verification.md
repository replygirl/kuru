# Verification

## 1. Advancing startup [critical]

- [x] 1.1 @runtime (agent) Drive the private supervisor exchange with a paused clock over several startup windows -> On macOS `server::startup_budget_tests::bootstrap_steps_renew_both_ends_of_the_private_exchange` passed on a paused clock. Five 4 s steps completed past the 8 s window. A step at the cutoff renewed the window once. Subsequent silence failed both supervisor and opener without granting access.
- [x] 1.2 @integration (agent) Start bundled Dolt through the native supervisor with progress enabled -> `initial_authentication_observes_progress_and_reaps_on_silence` observed the actual supervisor and authenticated acquisition count, opened a checked main pool and closed the server. Stage adoption, ready-template reuse and template versus cold store tests passed with bundled Dolt.
- [x] 1.3 @regression (agent) Exercise a legacy request and invalid progress -> `supervisor_progress_requires_opt_in_and_strictly_increasing_counts` passed with one legacy terminal frame, refused unsolicited, zero, repeated, decreasing and malformed counts, and expired blocked writes and an incomplete header. The bounded framing fixture also passed.
- [x] 1.4 @e2e (agent) Run the built CLI against a cold test project -> After package-owned `//packages/kuru-memory:prefetch`, four `kuru --test cli` cases passed locally. Cold and new projects kept JSON on stdout, unavailable owner activity preserved command success and markers appeared only on requested stderr. These used isolated demo fixtures without live providers.

## 2. Identity and cleanup [critical]

- [x] 2.1 @integration (agent) Encounter a foreign Dolt listener or genuine port collision -> The selected-port and authenticated foreign-Dolt fixtures passed on macOS, including a successful retry, three exhausted attempts, a persistent foreign mismatch surviving a later probe timeout and an unrelated premature exit without retry. A parent close during takeover did not retry.
- [x] 2.2 @integration (agent) Stall bootstrap or the initial authenticated probe and exercise parent departure -> `//packages/kuru-memory:test` passed 24 selected unit and six native lifecycle tests. The injected stalled project create reported its own phase after prior foreign evidence. A silent first authentication left no endpoint, released its exact lease and allowed reopen. Parent SIGKILL, supervisor SIGTERM, cancelled startup and failed startup all passed.
- [x] 2.3 @integration (agent) Exercise delayed opening pools, authored identity mismatch and post-open acquisition -> `opening_first_acquire_outlasting_the_floor_is_one_working_session` advanced a paused clock two full windows before a real slow acquisition. It kept the checked session. Opening identity rejection stayed terminal and `stage_pool_uses_startup_window_and_post_open_pools_are_statement_bounded` covered stalled opening and ordinary pool bounds.

## 3. Engineering checks

- [x] 3.1 @regression (agent) Check the memory package, Windows-target lint, docs, formatting and cospec -> Local macOS `mise run` targets `//packages/kuru-memory:lint`, `//packages/kuru-memory:lint:windows`, `//packages/kuru-memory:typecheck`, `format:check`, `docs:check` and `cospec:managed:check` passed, including generated docs links and anchors. Windows was cross-linted. Native Windows and Linux behavior and combined coverage remain CI work.

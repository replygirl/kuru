# Verification

## 1. Safe recovery [critical]

- [x] 1.1 @regression (agent) Resume a mode after changing its declared inputs against local Dolt -> Before the fix, `reset_recovers_after_a_mode_replaces_a_saved_signal_and_frame` reproduced `unknown condition signal` on inspection. Turn admission and a valid new signal also failed with no provider calls. After the fix, the same resumed session reported the scope and reset command. Reset restored the current ambient reading, contacted no provider and allowed an explicit retry followed by a fresh turn.
- [x] 1.2 @integration (agent) Exercise shared and session scope, changed revisions and invalid records -> Six focused runtime cases passed against isolated Dolt, including the five `tests::conditions` checks and `state_rules_survive_reopen_without_replaying_a_request_or_losing_wording`. The checks cover cross-session shared recovery, local isolation, stale and failed writes, preservation of unfamiliar rows, held pace, item visibility and exact replay.
- [x] 1.3 @e2e (agent) Exercise the idle command in a native terminal -> Two registry checks passed, including refusal while busy. The real macOS PTY test `native_profile_and_exercise_show_the_exit_and_stop_busy_dispatch` exercised 80 and 120 columns. At 120 columns an idle reset showed `Condition reset · Session`, `capacity 0.000`, `Frame plain` and the ready prompt.

## 2. Policy and guidance

- [x] 2.1 @regression (agent) Extend the compiled condition fixture before updating the pin -> `changed_behavior_requires_a_new_policy_revision` failed only for `condition` among 20 decisions. Pinned the observed `6508895f` digest in place of `f183a638`. Four focused condition and revision unit cases and both `mode_versions` tests passed, including the new ambient and zone boundary decisions.
- [x] 2.2 @integration (agent) Check user documentation and formatting -> `mise run docs:check` passed formatting, lint, site generation, artifacts, local links and anchors. The built HTML contains the reset command and the explicit guidance that reset does not resend. Scoped rustfmt and `git diff --check` passed.

## Local scope

The focused host run used `mise exec -- cargo test --locked --no-fail-fast --all-features -p kuru-core -p kuru-runtime -p kuru --lib --test mode_versions --test terminal` with the filters above. All 15 selected cases passed. Offline inputs and local fake providers covered the changed paths. The full workspace, other native platforms and live accounts were outside this focused check.

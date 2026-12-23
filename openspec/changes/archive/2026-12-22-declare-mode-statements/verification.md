# Verification

## 1. Authored meaning and refusals [critical]

- [x] 1.1 @integration (agent) round-trip a declarative fixture with explicit, absent and omitted choices -> All four cases in `mise run //packages/kuru-core:test` declarations passed, including the three standings, named defaults, behavior on all axes and a serde round-trip.
- [x] 1.2 @integration (agent) submit faulty statements on every axis together -> `all_six_axes_report_path_rule_and_origin_before_activation` aggregated independent failures with no runtime or provider constructed.
- [x] 1.3 @regression (agent) replace a contested choice and round-trip its account -> `a_contested_replacement_requires_valid_evidence_and_preserves_the_rest` passed for a round-trip, refusal and validated replacement.

## 2. Runtime and compatibility [critical]

- [x] 2.1 @eval (agent) activate a declared profile and exercise its choices in a scripted real-store turn -> `active_declaration_reports_names_without_exposing_the_human_account` passed with real isolated memory. The typed event and its wire replay name the relevant statements. The recorded requests contained no private account text.
- [x] 2.2 @equivalence (agent) check existing seed digests, authored orders and dispatch goldens -> All 121 core tests and the four `mode_baseline_tests` passed, including existing seed digests, direct dispatch, current signals, speaking and dream boundaries.
- [x] 2.3 @integration (agent) check event projection, terminal rendering, repository and documentation checks -> `mode_activity_explains_defaults_and_departures_outside_the_transcript`, host core/runtime/terminal lint, terminal Windows-target lint, typecheck, tooling lint and `mise run docs:check` passed. Native Windows execution is left to CI.

- [x] 2.4 @e2e (agent) run the real CLI against the local provider and inspect built-in terminal output -> `cli_speaker_trace_reports_current_activation_once` passed with the actual CLI and loopback Responses fixture, one measured choice and no default notice. No live account used.

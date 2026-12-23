# Verification

## 1. Activation and isolation [critical]

- [x] 1.1 @eval (agent) replay scripted turns across the original modes -> Four revised deterministic profiles passed, including the silent fallback, a stored high report, explicit zero, a real tie and the previous completed speaker.
- [x] 1.2 @integration (agent) exercise earlier state, resume, two session scopes, zero, a missing report and two fading rules -> The real-store test resumed the original session after another session and one silent turn. A one-turn fade chose 0.6 and a three-turn fade chose 0.7 from the same fresh reports. Both required a current contributor.

## 2. Speaking continuity and passing [critical]

- [x] 2.1 @integration (agent) drive a report shift in speaking under fixed and passing profiles -> A speaking report changed the next actor only under AfterReport. The next request had no tools left and no previous call, partial answer or note. The final public record and exact retry agreed without redispatch.
- [x] 2.2 @integration (agent) change target and focus precedence and stop a later selection with a real hook -> Three combinations of a caller target, focus and routed third peer chose the declared identity. A real stop hook prevented the second request and settlement.
- [x] 2.3 @regression (agent) round-trip legacy and current events and sessions -> Legacy sessions read without activation history. Event round trips preserved the original three fields and withheld malformed numeric evidence. The combined event, mode and activation run passed all 24 selected cases.
- [x] 2.4 @e2e (agent) run a terminal client against a deterministic turn and inspect its serialized trace -> The real CLI on macOS against the local Responses fixture returned exactly one speaker-selection event for the final actor, with maximum-activation and 0.7 in its detail.
- [x] 2.5 @equivalence (agent) run policy, runtime, static and documentation checks -> All 117 core checks passed. Host and Windows-target runtime and TUI lint, TUI typecheck, formatting, tooling and the public site build with link checks passed. Native Windows execution remains for CI.

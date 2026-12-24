# Design

## Context

The speaker selector already admits a bounded set of live, eligible
actors and resolves target, focus and authored fallback. An exercise
has one deterministic progression from a checked declaration, with
at most 64 completed turns. Ordinary turn settlement writes the
journal and related project state in a single checkpoint.

## Goals / Non-Goals

Use these boundaries for internal priority and shared work. Keep guided
exercise consent, actor grants, developer-defined speaker roles and
concurrency limits intact. Exclude inferred human needs, high-stakes
assessment and changes to the reference modes.

## Decisions

- Resolve priority after ordinary admission and activation. An extra
  classification call would spend tokens and grant a model discretion over
  order. A fixed list selects the first eligible matter. Need selects the
  greatest positive gap between an authored level and the current score,
  using declaration order for ties. A current procedure step takes priority
  when eligible. A directed speaker or a guided exercise keeps its own path.
- Reuse the bounded exercise cursor. A shared step's instruction must be an
  exact matter key, because arbitrary prose could silently run an exercise.
  Show the selected matter only to the speaking actor. Keep the other
  contender and the reason in human-facing evidence.
- Store one small marker per completed ordinal under the mode and the digest
  of the effective plan. Use a separate stop marker. An overwritable cursor
  could regress when a slower session completes. Identical markers for one
  ordinal commute and the existing turn checkpoint binds completion to the
  transcript. Check the contiguous prefix and replay the deterministic
  cursor on session and turn admission. No background polling is needed.
- Reuse the exercised cancellation and settle path for the stop command.
  Handle the shortcut before editing and overlays. Personal exercise
  control stays first, because silently opting out of both would cross
  scopes.

## Risks / Trade-offs

- [Conflicting live sessions] → A session can observe an older indicator
  until its next refresh. Reread shared state before each new turn and
  status request. A durable stop takes priority over any late marker.
- [Damaged state] → Validate the cursor against the plan. Reject invalid
  markers, holes and unreachable transitions.
- [Unnecessary cost] → A mode without a procedure reads no progress rows.
  Use a single bounded batch for the digest's markers.
- [Hidden authority] → Check mode restrictions before ordering and add no
  tool, permission or provider request. Keep the terminal exit available.

## Operational surface

The existing project state and checked session driver own persistence.
Only isolated local provider fixtures exercise the new declarations.
No external request, deployment or separate service is introduced.

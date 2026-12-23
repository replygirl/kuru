# Design

## Context

The current memory trait calculates a plan from active parts. The runtime holds a dream lease, validates a plan on a candidate, stages a membership record and retains the candidate for exact recovery after cancellation. An existing membership-only undo record must remain readable.

## Goals / Non-Goals

Keep declaration data pure and replayable, with the runtime as the sole holder of memory authority. The scope in the proposal excludes shipping stages, changing the built-ins or moving private data here. Existing shared storage and permissions remain independent.

## Decisions

- Use closed serializable conditions and ordered steps. A script evaluator would add unbounded inputs and authority. Limit each named development track to one step per dream and reject conflicting plans. The reference profile has no tracks and performs no stage lookups.
- Retain a recorded observation time for elapsed conditions. A fresh clock read inside a rule would make replay unstable. Typed findings bind an allowed author and declared code to the project, mode and session. The evaluator receives structured values only.
- Evaluate the effective plan on the candidate before inference. Findings during that dream can first affect the following evaluation. This keeps all participants on one plan and avoids a second inference pass.
- Keep development as ordinary versioned state. Store previous stages with the prior membership in the existing undo slot when either changes. A separate branch or compensation would expose inconsistent combinations.
- Supply committed stages to the visibility policy when assembling a request. The policy still returns checked context sources. Rules have no direct access to actors, credentials, permissions or budgets.

## Risks / Trade-offs

- [Stale or edited records] → Check scope, declared subject and allowable value before evaluation. Unknown data fails closed.
- [Published stage ahead of membership] → Evaluate on the private branch, promote from the exact candidate target and read committed state under the selected memory view.
- [Tool scope] → Offer only a part's declared finding codes. Check again on dispatch and use the existing tool and hook budgets.

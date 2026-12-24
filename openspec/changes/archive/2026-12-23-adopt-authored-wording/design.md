# Design

## Context

Stored membership mixes authored identities, dream additions and live changes. Every opener already reads a coherent snapshot before seeding. The launch profile and its digests are immutable for the selection.

## Goals / Non-Goals

Reconcile changed instructions against that snapshot and reuse the same comparison in read-only inspection. Preserve ordinary launch and turn read counts. No new profile files, names, identities, policy changes or commands in this step.

## Decisions

1. Compare stable IDs and exact instruction strings. A part's name, role and activity can change independently. Respect every existing non-instruction field.
2. Reuse the checked membership expectation and publish once after workspace validation. Reload on change and verify the latest snapshot after any conflicting write. Never infer acceptance from a lost reply.
3. Preserve the durable membership when projecting requests. Look up the admitted instruction by identity, borrowing from the reference role policy. Limit temporary copies to changed relationship members. This avoids changing roster writes by an older session.
4. When undo restores an old member use the instruction held by the current matching identity. Retain later live changes and preserve the original bytes of dream-created members.
5. Compare the projected session with the retained JSON already loaded under its driver. Skip the duplicate publication if they match exactly. Continue to save new sessions, catalog changes and cleared focus, preserving their normal recovery paths.

## Risks / Trade-offs

- [Mismatched generations] → Compare real captured requests and their versioned revisions from two sessions on the same store.
- [Concurrent roster edit] → Use the existing conditional write and recheck. Leave competing changes intact.
- [Hidden writes on inspection] → Separate comparison from publication and prove the head does not change.

## Operational surface

One automatic membership revision may appear on opening a selected pool with changed authored instructions. It uses the existing ownership, history and recovery paths. Read-only comparison is available independently of admission.

# Design

## Context

The event loop owns operation generations, cancellation, approval channels and terminal input. The composer retains literal UTF-8 independently of its visual paste chips.

## Goals / Non-Goals

Keep the queue in the terminal until dispatch. This change leaves running turns, durable ownership, permission decisions, and replay semantics unchanged.

## Decisions

- Keep entries in insertion order with an independently selectable index. Charge the literal bytes plus restoration separators against the composer limit. Independent per-entry limits could make cancellation lossy.
- Feed queued entries into ordinary dispatch without installing them in the live draft. Simulated key presses would disturb the cursor, paste chips and modal input priority.
- Decide whether to continue from the typed settlement and session identity. Inferring this from status text would make failure recovery depend on presentation.
- Keep commands separate on recovery. Concatenation with draft text could turn that text into command arguments.

## Operational surface

No subprocess, network or storage capability is added. Queued input lives only for the current UI session. The help and footer expose controls and a narrow display still shows selection and queue length.

## Risks / Trade-offs

- [An immediate input event overtakes a queued turn] → Drain before scheduling the next read, using the same submission code.
- [Review or cancellation changes the intended recipient] → Keep reviews modal and restore on failure, cancellation or a recipient change.
- [A huge recovery overflows the draft] → Enforce one recoverable byte bound on edits and enqueue.

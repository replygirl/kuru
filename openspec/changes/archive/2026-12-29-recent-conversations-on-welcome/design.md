# Design

## Context

The catalog orders sessions by recent activity, while public transcript records own admission times. The full picker resolves workspaces and loads runtime state for every session. The interactive event loop already owns bounded asynchronous reads.

## Goals / Non-Goals

**Goals:** Keep the first frame responsive and display only a short projection of existing public data.

**Non-Goals:** No full session traversal, reusable prompts, private actor history, plaintext storage or new session lifecycle operations.

## Decisions

- Use a bounded active catalog page and bounded public reads on the same read cut. Loading every runtime state would scale with the project. Composer recall could include unsent or unrelated command text and lacks public timestamps.
- Match the continuation workspace and reserved-session rules. Keep cross-workspace and removed choices in the full picker to avoid exposing their prompts on startup.
- Bind rendered rows to stable IDs. Use the existing resume dispatch so selection checks, draft handling and driver admission remain centralized.
- Read once per welcome visit in the background. A synchronous load or per-frame refresh would delay the prompt and compete with live turns.

## Risks / Trade-offs

- [Recent empty sessions crowd out earlier ones] → examine a small surplus of candidates, retain the path to the full picker and never scan indefinitely.
- [Missing timestamps, non-text content and control characters] → use honest fallback labels, bounded single-line text and exact saved mode.
- [Stale completion] → scope displayed results to the originating welcome and discard them when it leaves.

## Operational surface

The welcome screen shows eligible local conversations when space permits. Readers can click a row or use the existing session picker. The plain terminal and other clients keep their current startup behavior.

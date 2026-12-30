# Design

## Context

Kuru arms approval keys only after a successful draw. Compact tool prompts distribute choices across a single line. Other reviews wrap complete labels and show disabled decisions or require a larger terminal. Remote and local review channels can replace requests between input events.

## Goals / Non-Goals

**Goals:** Allow a deliberate click to choose the same enabled answer as the keyboard, even across remapping and compact layouts. Keep the question, draft and other tools isolated.

**Non-Goals:** No changes to grant policy, workspace preflight, storage, keyboard or plain mode, other review panels or provider protocols.

## Decisions

- Record trusted labels and cell bounds as the choice rows are laid out. Matching strings on the screen could mistake untrusted scope or preview text for an option.
- Keep the pending press in the view, outside the rebuilt frame. Invalidate it whenever the review changes, including identical-looking replacements. Recheck the displayed bounds and option on release. A press alone could approve during a drag.
- Dispatch the typed decision through the same eligibility checks as a keyboard answer. A synthesized key might be remapped into another context.

## Risks / Trade-offs

- Stale geometry after a redraw → require a matching completed choice and cancel the press on resize or interrupted input.
- Hidden or disabled options → only publish enabled answers for a complete review and recheck eligibility before dispatch.

## Operational surface

The existing native Kuru terminal on macOS, Linux and Windows receives ordinary press and release reports. Keyboard decisions remain available when a terminal reserves mouse gestures. No new services, connections, secrets, dependencies or binary targets are needed. Tests run in isolated terminals with temporary workspaces, fixture credentials and loopback servers.

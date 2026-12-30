# Design

## Context

The window measures each message in a bounded transcript page, pairs short prompts with responses on wide displays and tracks a reading anchor separately from following the tail. Targets are valid for one rendered frame.

## Goals / Non-Goals

**Goals:** Reuse the prompt layout, anchors, hit targets and session paging machinery. Keep idle frames inexpensive.

**Non-Goals:** No edits to saved or model-visible text, no new history catalog and no folding of responses, approvals or editor paste chips.

## Decisions

- Measure the prompt in its display column and reserve a row for the fold control when it saves space. Byte limits would split characters and ignore wrapping.
- Key presentation state to message identity in the retained view. Row numbers move during scrolling and a global toggle would disturb unrelated exchanges.
- Use the existing current-session history path to return to the tail. Scrolling the loaded page to its end could silently leave the reader behind.

## Risks / Trade-offs

- [Hidden matches and truncated copies] → keep original text and reveal search targets before mapping their reading position.
- [Stale coordinates after resizing or switching session] → consume only current targets with applicable navigation state.
- [Remeasurement during streaming] → retain existing unchanged-message reuse and exercise it in tests.

## Operational surface

Readers of the interactive conversation see fold affordances on long prompts and a way back to the latest output while browsing. Existing command-line and plain output remain unchanged.

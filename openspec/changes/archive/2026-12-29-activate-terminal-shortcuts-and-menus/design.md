# Design

## Context

The terminal publishes completed-frame targets and uses contextual shortcut bindings. The editor has literal text, displayed paste chips and a grapheme-aware caret. Queue entries already have submission tickets. Menus own their displayed ordered selections.

## Goals / Non-Goals

**Goals:** Make the printed controls work with mouse capture, preserve remapping, anchoring and busy handling, and prevent clicks through a menu or review.

**Non-Goals:** No new preferences, input protocol, stored draft format, automatic command execution, provider changes or change to permission decisions.

## Decisions

- Emit control rectangles with the widgets that calculate their layout. Scanning terminal output would mistake untrusted draft or message text for controls.
- Translate applicable shortcuts with the configured binding, following the existing numbered-menu approach. Reuse checked command and mention insertion, picker acceptance, editor movement and queue dispatch. Reimplementing them in a mouse-only branch would fork policy.
- Validate current context and use ticket identity for waiting drafts. A row number alone can move to another submission while work is settling.
- Keep the current editor selection anchor and convert from the visible projection before moving. Byte-relative movement cannot represent wrapping or joined emoji.

## Risks / Trade-offs

- [Hidden or superseded choices] → clear targets on frame changes, respect modal owners and verify visible rows against current options.
- [Remaps and narrow displays] → use terminal cell widths of actual labels and skip clipped controls.
- [Expensive redraws] → store small rectangles and identifiers only for visible controls. Never duplicate queued text or the full menu in target state.

## Operational surface

Mouse capture remains optional. Terminal users can click the shortcuts and menu entries they see. Keyboard and plain-terminal controls continue to work.

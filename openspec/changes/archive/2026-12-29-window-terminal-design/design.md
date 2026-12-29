# Design

## Context

Ratatui currently lays out a stream of transcript items around the framework scene, status and editor. Stable message identities, card anchors, bounded render caches and terminal hit targets bind the visual rows to the user's actions. H pairs questions with answers, aligns activity beside the corresponding turn, and stacks the conversation as space runs out.

## Goals / Non-Goals

Adopt the final H hierarchy, palettes, braille artwork, typography, gutter and active row on the real interactive surface. Preserve capabilities, decision authority, semantic theme overrides, keyboard map, accessibility, canonical drafts, transcript navigation, and responsive behavior. No fabricated participants, histories, permissions or synthetic time estimates.

## Decisions

- Adapt the native view and rendering boundaries. A browser, Node process or second state machine would break the single input and decision path.
- Derive responsive geometry from actual cells and item identities. Independent scroll positions for each column would detach replies and calls. Use compact and stacked fallbacks when there is insufficient room, keeping wide prose, long tables, Unicode and open cards legible.
- Draw from existing runtime events and public projections. Replaying the illustration's sample data could imply false contact or disclose private memory. Treat mode contours as decoration, keep factual names and activity explicit, and use the existing animation clock.
- Reuse draft layout, bindings and approval targets to paint the composer and associated hints. A separate editor would diverge on paste chips, selection, modal ownership, display widths and rebinding.

## Risks / Trade-offs

- Reflow can move an anchor or leave stale pointer targets. Exercise selection, paging, resize, review and tool expansion through completed frames.
- New artwork may increase idle work or reduce contrast. Bound the cell area, respect motion and color capabilities and check frame cost and redraws.
- Labels can collide in small panes or with custom modes. Preserve essential controls and the plain interface, verify tiny and practical sizes, and keep fallback behavior readable without color.

## Seam ownership

The runtime remains the only source of sessions, activity and approvals. The terminal view owns input, history, selected calls, clocks and drafts. Native presentation owns geometry, painting, cached layout facts and visible hit targets. No production state migrates.

## Operational surface

The installed native executable uses the same terminal, color and motion capabilities on every supported target. Check rendered cells locally and exercise the binary in a PTY. The presentation adds no server, credentials, connection requirements or separate executable.

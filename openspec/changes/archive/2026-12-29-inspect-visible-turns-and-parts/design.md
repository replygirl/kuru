# Design

## Context

A public message has a projection ID, an optional speaker ID and a place within a displayed exchange. The window keeps only a few public pages. A selected message can already be copied. Separately, the runtime tracks who is addressed and who is participating.

## Goals / Non-Goals

**Goals:** Give readers local, reversible inspection, accurate public attribution, stable reading position and useful empty states across screen sizes.

**Non-Goals:** No private part timeline, reply browser, replay, routing change or new storage index.

## Decisions

- Register targets with the same exchange layout that emits each label. Pairing by display name, row number or proximity would let a notice or page change reassign a click.
- Keep a compact detail view beside the conversation controls. Share the existing public selection path for copyable text. Opening a private inspection command on a public click would expose a different kind of data.
- Resolve part contributions from public speaker IDs. Check current messages first when at the head. When needed, read bounded public pages off the paint path while the choice remains current. A full-session clone would scale with chat length.
- Preserve current tool header precedence, modal ownership and the keyboard commands for inspection and copying. Repeated clicks and dismissals keep drafts intact.

## Risks / Trade-offs

- [Reflow and untrusted content] → constrain excerpts to the available cells, preserve public text, test narrow and wide frames.
- [Late or stale results] → tag lookups to the selected session and part, invalidate on context changes and test replacement.
- [Sparse history] → show only information backed by the current public view and distinguish unavailable data from no contribution.

## Operational surface

The interactive terminal gains exchange and part details on explicit selection. The plain transcript, saved sessions, permissions, provider requests and public command syntax stay unchanged.

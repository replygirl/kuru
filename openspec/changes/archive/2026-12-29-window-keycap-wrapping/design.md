# Design

## Context

The phone rule allows a line break within a key name. VitePress also renders all links before measuring the available space. Without hydration those links share one line indefinitely.

## Decisions

Let surrounding text wrap around each key. Allow links to use a second row while VitePress measures the header or scripting is off. Keep the existing component, dimensions and link order. Truncation would hide destinations.

## Risks / Trade-offs

Extra rows can overlap content or interfere with the overflow menu. Check actual link bounds and navigation at the breakpoints with and without JavaScript.

## Operational surface

The existing VitePress export supplies the same static files at `/kuru/`. Verification uses local browser requests against that export. The change requires no service, credentials or deployment changes.

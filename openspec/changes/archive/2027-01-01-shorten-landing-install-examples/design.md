# Design

## Context

The landing page uses the same Markdown include as the two installation walkthroughs. Hiding content with CSS would leave it in copy targets and exported Markdown.

## Decisions

Keep the existing switcher and give the landing page its own short examples. Compare them to the guide commands in the documentation checks. Keep the full instructions link for each installer.

## Operational surface

The site stays static. This change needs no new dependencies, network requests, browser storage or credentials.

## Risks / Trade-offs

Check all five choices against the guide to catch drift, including shell PATH settings. Check the static fallback and clipboard contents as well as the visible height.

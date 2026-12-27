# Design

## Context

The footer always advertises palette acceptance. An unselected argument or one filled by Tab instead leaves submission with the composer. Both actions default to Return, which hides the binding mismatch.

## Decisions

Use the same selection condition for key handling and the full footer. Keep the existing compact footers, which omit this action. Continue to use the legend helper so personal bindings are displayed and defaults incur no extra allocation.

## Risks / Trade-offs

A Tab-filled value still has an index for cycling. Test it separately from a value highlighted with the arrows. Preserve composer bindings, including Send, when the palette defers. An otherwise bound accept key should not be treated as text. Keep the text within the existing width threshold.

## Operational surface

This is a local change in the shipped terminal on all supported platforms. No listener, container, remote endpoint, secret, connection limit or binary requirement changes. Exercise the footer in a real terminal with the offline demo and temporary state.

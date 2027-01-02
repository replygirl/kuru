# Design

## Context

Dolt 2.9.1 changed the outcome of an ascending sort outside a derived table with an inner descending limit. A namespace containing sequences 1, 3 and 4 returned 1 and 3 for a limit of two. The requested suffix was 3 and 4.

## Decisions

Order the single namespace query by its existing index in descending order and apply the limit in SQL. Reverse the bounded iterator before decoding, so callers still receive oldest to newest within the selected suffix. The session readers already use descending selects. Keep the branch-pinned transaction for count and suffix together. Preserve every schema-specific projection and the sequence used to decrypt each row.

## Risks / Trade-offs

A missed call site could show different rows for the same limit. Exercise the namespace history, window and note readers against the same interleaved dataset and verify candidate isolation. Guard against reversing a zero-length or single-row suffix incorrectly.

## Operational surface

Both headless and interactive commands use the existing private, locally supervised Dolt service through the same read APIs. The fixtures compare 2.3.5 with 2.9.1 on macOS Arm64. Connection limits, network bindings and credentials stay unchanged on all five targets.

## Integration contract

The database selects the newest rows for one exact binary namespace. Rust restores chronological presentation in memory without fetching any extra rows or imposing a new ordering on stored data.

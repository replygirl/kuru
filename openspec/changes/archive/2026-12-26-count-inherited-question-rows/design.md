# Design

## Context

A fork reads inherited turns from the original session. It positions the raw stream by skipping the newer turns, including an admitted turn still in progress. The public journal stores a question and any answer together. The raw transcript stores the two speakers separately.

## Goals / Non-Goals

Preserve exact alignment in pending and settled turns. Leave visibility, source validation, addition indexes and stored rows unchanged.

## Decisions

Count a second raw row only for a question with a nonempty answer. This matches the public message expansion without allocating messages or projecting content outside the fork's history.

## Risks / Trade-offs

Overcounting a dismissal could skip the actual inherited row. Check the same inherited lines before and after dismissal, including an exact repeat in the source and later nested lookups by address.

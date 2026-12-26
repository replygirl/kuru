# Design

## Context

The session catalog points into a predecessor chain. Its original user entry stays immutable while additions, interruption evidence and settlement can update the terminal body. A late retry can complete as a separate node linked to an interrupted original. The storage codec already protects the two cells independently.

## Goals / Non-Goals

Support calendar selection from a committed transcript. Preserve exact retry identity, existing chronology and public content. No client clock, calendar index, background conversion or inferred dates.

## Decisions

- Assign milliseconds since the Unix epoch after the store verifies a fresh request. Client clocks and a second mutable timestamp would make repeated checkpoints disagree.
- Version the user entry inside its existing protected cell. Preserve older decoders and require a well-formed dated envelope on the new format. A schema migration or rewriting older records would add work and provide no reliable historical time.
- Keep the logical date on the original user entry. Assistant-only continuations retain their link instead of repeating the user's text. The predecessor chain remains the authority for display order even if the system clock changes.
- Make the optional admission field explicit in the checked private protocol. Public text and request messages retain their existing typed shapes.

## Risks / Trade-offs

- Clock error → reject an unsupported date rather than wrapping. The time represents the local machine's clock, with no claim of independent verification.
- Legacy format confusion → exercise old data and malformed dated records, including additions and interruption markers.
- Sealed state drift → keep encoding at the existing cell boundary and test reopen with real storage.

## Integration contract

The memory service remains the only public-turn writer. It returns the admission in the existing `PublicTurnRecord` as optional UTC Unix milliseconds. Refresh the service contract pin and verify its round trip against isolated managed storage. Keep the canonical session, node and turn identifiers unchanged. A new tagged body is required only for dated originals, preserving older undated reads.

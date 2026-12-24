# Design

## Context

Policy validation and namespace grants protect raw history. The note consumer and human command still compute their own suffix. Typed compaction records include the actor and source locations in their digest, and the current cursor refers to that digest.

## Goals / Non-Goals

Make a change of layout a single checked mutation, including the active descriptor. Keep all public transcripts, fixed state keys, schema versions and dream promotion behavior in place. Human corrections and a directory cascade remain separate work.

## Decisions

- Use closed layout variants with safe single-component groups and a fixed owner slot. Arbitrary templates would require proving disjointness over every future identity.
- Resolve both locations before granting access. Read the published layout for inspection, since loading a built-in profile alone can miss an existing alternate location.
- Route the move through the same statement-observed writer as other receipted mutations. Require the only live driver and reject pending candidates. A parallel staging branch could let another session publish under the old policy during a move.
- Validate a scoped inventory against the retained membership and the published layout before changes. Rebind summary IDs and cursors together. Re-appending messages would lose signed sequences, provenance and exact typed content.
- Offer a revision tool only where a named part can see its own notes and satisfies the turn threshold. Bind a reference to the note's namespace, sequence and old wording. A bare sequence could overwrite a more recent correction.

## Risks / Trade-offs

- Large histories → scan distinct namespace keys on actual transitions and process summary bodies in bounded batches. Leave normal turns on existing access paths.
- Interrupted writes → rely on the existing transaction, request outcome and driver guard. Reopen checks the published descriptor.
- Unknown stored owners → refuse with the offending identity. Keep the original layout usable without silent fallback to an unrelated namespace.

# Design

## Context

A promoted dream records a part's name, role and standing to avoid undoing work owned by another mode. Reopening the project with a reviewed file can update a declared part's label without changing the retirement the dream applied. The combined test failed at the active roster check after undo.

## Decisions

Keep matching the stable identity and standing. Recognize labels supplied by the newer reviewed file when matching an authored seed. Preserve the later revision guard, the ordinary comparison for independent additions and shared members, and the final application of the reviewed file. Use the existing undo record and conditional write.

## Risks / Trade-offs

An overly permissive match could roll back a second mode's change. Exercise both directions of the existing shared-mode cases and retain the check for a later user revision. No history or schema migration is needed.

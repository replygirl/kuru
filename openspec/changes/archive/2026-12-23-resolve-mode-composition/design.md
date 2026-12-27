# Design

## Context

The six policies already share a declaration resolver, validation and versioning. Standalone definitions record named defaults as well as explicit choices.

## Goals / Non-Goals

Resolve contributions without a runtime supervisor or a second turn loop. Make equal labels, conflicting IDs and private locations explicit. This increment covers pure resolution and scripted runtime injection. Authored discovery, membership persistence, switching, provenance and UI follow under their own checks.

## Decisions

- Bound distinct members separately from active units. Validate the submitted order and reject duplicates before constructing a combined set. Keep member references flat to bound work without recursive lookup.
- Carry the actual resolved statements of a complete source. A partial source can contribute only explicitly supplied choices. Resolve contested session choices by name. Roles come from each declared part source in order, with one owner of collective role rules.
- Separate the origin of each part from its storage location. Validate reuse against the standalone layout before a grant is possible. Keep a record beside the declaration, omitted for single profiles, so versions include member and precedence changes.
- Use the existing declaration reader and final mode checks for combined statements. A parallel set of runtime conditions would risk admitting a relationship, store or speaker absent from the effective roster.
- Use ordinary runtime request capture with scripted completions. Check which actor receives which context and who actually speaks.

## Risks / Trade-offs

- Adding a new statement might omit it from an axis. Check the complete set of names and fail closed on unknown entries.
- A qualified display label could obscure the original identity. Preserve IDs and keep role and membership ownership separate.
- A grant valid for a member might name a missing principal. Recheck it against the assembled set and keep the private-history invariant.

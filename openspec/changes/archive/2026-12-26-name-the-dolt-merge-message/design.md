# Design

## Context

The ordinary merge passes `-m` to Dolt. In a branch procedure that spelling denotes a rename.

## Goals / Non-Goals

Make the option unambiguous. Keep merge outcomes, the revision graph and branch retirement unchanged.

## Decisions

Use the bundled engine’s `--message` alias at the existing call site. Teaching the source check to exempt particular queries would require distinguishing SQL from Rust strings and could hide branch operations.

## Risks / Trade-offs

A difference in how the procedure parses the bound message could change provenance. Verify the persisted message and parents with the real engine.

## Seam ownership

The memory store still owns the candidate connection, pending receipt and rollback. The server alone proves that sessions have ended before branch retirement.

## Integration contract

The same Dolt session receives the merge procedure with a fixed option followed by the bound revision description and physical live revision. Existing real-store tests cover conflict, success and exact promotion. No schema migration is required.

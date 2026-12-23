# Design

## Context

The direct schema guard formats the observed version in an untyped error. Other paths check the usage branch, service identity or restore input separately. Wrapping errors for diagnostics can erase the distinction.

## Goals / Non-Goals

Use the owning version registries as limits and carry numeric version evidence across boundaries. Preserve unrelated corruption, service identity, protocol and old-schema errors. Indexing and legacy import are separate work.

## Decisions

Keep a typed condition at the comparison sites, preserving it when adding context. Inferring it from diagnostic strings would fail across wrappers and could classify an unrelated failure. Check the independent usage version before allowing migration effects. Test with actual committed future versions so the exercise includes admission and cleanup.

## Integration contract

The memory package owns Dolt branch and backup checks. The local service handshake already carries schema evidence. Only use evidence tied to the intended project and checked owner. Reuse the existing private protocol and separate its compatibility errors from data-format refusals.

## Risks / Trade-offs

Untrusted or malformed inputs may contain arbitrary version claims. Keep normal structural, identity and integrity checks and report only bounded schema facts. Fail closed when evidence is missing.

## Operational surface

The built CLI uses the bundled local engine. Native fixtures own their private stores and services. No remote endpoints or credentials.

# Design

## Context

The private report currently stores an integer, including a separate invocation failure path. The process extracts that same number from a typed error. The conditions use snake case serialization.

## Goals / Non-Goals

Provide an exhaustive guide check. Preserve numeric JSON, local-only checks, redaction, status precedence, output and process exits. Adding diagnostic probes belongs to other changes.

## Decisions

- Represent the integer statuses as a closed enum at every construction site and serialize each through its existing number. A second test list of constants could drift.
- Derive variant iteration only during tests using the existing Clap dependency. This avoids parsing Rust source or changing the production parser.
- Check documented condition tokens and the exit-code table separately. A generic text search could match a number in unrelated guidance.

## Seam ownership

The doctor owns observations, precedence, text, serialization and the typed exit. CLI execution hands the number to the existing process boundary. Tests alone inspect the checked-in guide. There is no shared mutable state.

## Operational surface

Run the built CLI with isolated homes, fixtures and project roots on native hosts. No new credentials, network endpoints, startup tasks or release artifacts.

## Risks / Trade-offs

Output drift → keep installed CLI behavior tests unchanged and check JSON numbers. Guide formatting → test a missing condition and status explicitly while allowing table padding changes.

# Proposal

## Why

The workspace has no common lint preventing assertions on fallible inputs from returning to shipped code. Platform-specific paths, release tools and disabled lint groups need the same review boundary as the runtime.

## What Changes

- Deny six Clippy panic restrictions in ordinary package lint tasks, including the platform crate's independent lint table.
- Reject checked-in suppression routes outside test-only scopes and single reasoned statements with the existing repository guard.
- Verify macOS-only branches in required CI, alongside existing host and Windows checks.
- Document the narrow exception, poisoned-state policy, test scope and limitations.

## Capabilities

### New Capabilities

### Modified Capabilities

- `repository-delivery` — enforce panic-site review across supported hosts and shipped tooling.

## Impact

Root workspace lint policy, the platform manifest, package test entry points, repository tooling, existing CI lint steps and contributor docs. No change to runtime behavior, unsafe-code ownership, coverage threshold or installed dependencies.

## Surfaces

- [ ] interactive — no CLI changes
- [x] deploy — selected package linting within existing CI jobs
- [x] integration — pinned Cargo and Clippy semantics and the repository policy
- [ ] agent-behavior — no model or prompt changes

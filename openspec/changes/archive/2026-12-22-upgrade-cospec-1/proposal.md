# Proposal

## Why

Kuru uses a standalone cospec binary for the same change workflow locally and in CI. Version 1.0.0 adds stricter scenario validation, worktree-aware hook detection and native Windows Arm64 support.

## What Changes

- Pin the standalone 1.0.0 release and refresh verified mise records for supported hosts.
- Regenerate managed integrations through the pinned task and verify all living specifications, including any scenario wording that needs an explicit step.
- Keep maintainer setup and CI in sync with the installed commands.

## Impact

The root mise pin, lockfile, cospec-managed integrations and contributors' verification commands are in scope. Application code and runtime dependencies are unaffected.

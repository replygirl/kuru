# Proposal

## Why

The Windows shell requires local roots and atomic membership in an owned Job. Existing end-to-end cases exercise ordinary workspaces and failed verification after creation but do not isolate either preflight check.

## What Changes

- In `packages/kuru-platform/tests/windows_commands.rs`, check local drive spelling and refusal of relative, UNC and device paths.
- In the same target, check that a request without the owned Job is rejected before a package identity is registered or an executable is opened.

## Impact

Two native Windows checks in the existing command target. No process launch, external connection, production change or new CI job.

# Proposal

## Why

The manual now documents the built-in choices on both the global mode flag and the target of the modes command. The existing test counts one listing and misses the second command's help, errors and completions.

## What Changes

- Extend the installed binary fixture in `apps/kuru-tui/tests/cli.rs` to cover both inputs and count manual choice lists by the options that use them.
- Keep the malformed project, private-state absence check and independent command invocations for all supported shells.

## Impact

The existing local CLI test adds one help request, one rejected value and four completion requests. No application or user-facing behavior changes.

# Proposal

## Why

The new Rust APIs represent native file flags, terminal dimensions and tokenizer requests differently. Kuru must keep its existing file protections, prompt boundaries, CLI output and test observations when the shared library graph changes.

## What Changes

- Convert the Windows SDK byte flags at the existing platform boundary and preserve handle checks.
- Bind explicit encoding and decoding options for the local reviewer and check the CLI completion spec against executable extensions.
- Adapt delivery observation, TLS test fixtures and terminal parser setup to the updated APIs. Keep test sizes, input limits and coverage gates intact.
- Resolve compiler diagnostics for MCP startup ownership, the membership fallback and the backup cancellation test without changing their outcomes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

The changes affect internal call sites and tests in kuru-platform, kuru-connectors, kuru-delivery, kuru-runtime, kuru-memory and kuru-tui. The companion build change owns dependency resolution. Public commands, authority, persisted state and protocol contracts stay the same.

## Surfaces

- [x] interactive — terminal and shell completion compatibility
- [ ] deploy — runtime topology
- [x] integration — Rust crate interfaces and Windows API types
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape

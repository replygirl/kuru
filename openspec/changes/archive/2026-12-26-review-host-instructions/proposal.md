# Proposal

## Why

The Rust builder can enable tool reviews but it cannot enable instruction reviews. A nested file or project skill can require a new decision during a turn, so even an approved launch currently refuses that action without an offer to the host. The host also misses the CLI warnings about unverified worktrees and unavailable external agents. The guide omits the account setup for the example's separate data directory.

## What Changes

Expose the control layer's existing private instruction offer through a separate opt-in. Keep workspace trust, instruction trust and tool permission distinct. Accept only a live one-use decision or rejection. Share launch diagnostics with the CLI and explain destination review and account setup.

## Capabilities

### New Capabilities

### Modified Capabilities

- `rust-host` covers private supplemental review and matching startup notices.

## Impact

The changes affect the SDK builder, events and session answers in apps/kuru-tui, the sample executable, its integration tests and the embedding guide. They preserve the public turn stream, review evaluator, authority manifest, data format and provider route.

## Surfaces

- [x] interactive — the sample host shows and accepts a separate human decision
- [ ] deploy
- [x] integration — the public Rust SDK gains an opt-in event and answer path
- [x] agent-behavior — a checked supplemental review can enable existing nested instruction activation

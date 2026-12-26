# Proposal

## Why

The Windows MCP test expects a dismissed request to return to the composer, but the frame helper also requires the empty placeholder. The failed native trace shows the complete retained draft and the cancellation notice.

## What Changes

- Wait for the cancellation notice, unchanged turn count and exact draft in `apps/kuru-tui/tests/support/mcp_inputs.rs`, then check the visible cursor after that draft before editing it.

## Impact

The ConPTY case keeps the existing request, retry, and no-turn checks. It uses the current timeout and adds no test process.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

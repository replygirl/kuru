# Proposal

## Why

A person asking for a checked JSON answer gets only a prompt instruction on Messages and Chat Completions today. A model that advertises structured outputs can also constrain generation on the server. Strict function support alone gives no such assurance about the final answer.

## What Changes

Send each adapter’s native response format when the selected model advertises support and the answer schema fits the route's accepted subset. Preserve instruction guidance for other requests, the current tool policy and Kuru's own final answer check. Use the same request for offline sizing, retries and dispatch.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` — select a native answer constraint for a checked model on these two routes.

## Impact

Changes affect model discovery and request construction inside kuru-connectors, isolated HTTP and headless CLI fixtures, and the protocol and command references. No new options, account access, wire revision, dependency or migration.

## Surfaces

- [x] interactive — existing headless output check
- [ ] deploy
- [x] integration — Chat Completions and Messages request formats
- [x] agent-behavior — final answer instructions and constraints

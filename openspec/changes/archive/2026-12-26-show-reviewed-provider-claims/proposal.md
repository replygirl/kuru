# Proposal

## Why

Workspace preflight already requires a grant when a project supplies a Chat Completions connection. The complete manifest display omits that claim, so someone can persist a decision without seeing everything it covers.

## What Changes

Show the same redacted provider connection claim during status, persistent approval and pre-terminal workspace review. Keep the existing exact grant digest and command-specific authorization checks.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the terminal application's common claim filter and the existing isolated Chat Completions CLI fixture change. The existing workspace-trust requirements already describe the correct behavior. No configuration, network or persistence contract changes.

## Surfaces

- [x] interactive — command line manifest and the shared local review
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

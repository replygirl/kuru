# Proposal

## Why

A history entry currently gives a short version but cannot show the underlying operation or who wrote each record. Someone reviewing an upgrade also needs a way to compare current and retained part instructions without launching the pool.

## What Changes

- Add detailed revision inspection to the existing memory history commands. Display full writer and version evidence, checking any part wording against the membership at that exact revision.
- Add a read-only check for changed authored instructions to the command line.
- Show compact profile and prompt digests beside any author label in the terminal mode picker. Leave ordinary conversation, status, provider requests and configuration unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-scoped-memory-provenance` specifies operator inspection of recorded versions and recoverable wording.

## Impact

Changes the runtime's privileged projection, CLI and TUI history commands, mode picker, native fixtures and user documentation. Reuses the existing checked revision and membership operations. No schema, wire, dependency or authority changes.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

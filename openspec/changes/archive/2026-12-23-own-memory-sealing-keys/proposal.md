# Proposal

## Why

Project sealing needs one recoverable key for a data directory, even when two independent owners initialize together. The existing native boundary knows only MCP secrets, and a restored backup may outlive the computer where its key was created.

## What Changes

- Give memory its own fixed service and envelope at the platform boundary, retaining the MCP codec and binding.
- Prove serialized initialization, checked readback, a single acknowledged recovery handoff and exact recovery for an existing identity before connecting the private owner API to storage.
- Keep key material out of the directory marker and error reporting. Preserve distinct missing, wrong, denied and unavailable failures.

## Capabilities

### New Capabilities

### Modified Capabilities

- `native-secret-storage` covers the memory service and its consumer's checked lifecycle alongside the existing MCP service.

## Impact

`kuru-platform` gains one bounded native service choice. `kuru-memory` gains private key ownership exercised against isolated test providers. Workspace dependency pins cover randomness and transient secret cleanup. No changes to ordinary opens, command surfaces, database format or active service protocol.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior

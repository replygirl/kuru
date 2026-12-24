# Proposal

## Why

An external MCP client can see available Kuru parts but cannot ask them a question. A client needs a normal public answer and a way to continue that conversation while preserving the pool's ordinary approval and recovery rules.

## What Changes

- Add the independently permissioned `ask_pool` tool to both forms of the launched stdio server.
- Run a controlled, journaled turn with an optional explicit part and return only the settled public result. Keep the conversation in a resumable session in its original workspace.
- Adopt the existing session launcher, provider, instruction, budget and tool checks. Drain active work on cancellation or loss of the client.
- Document and test the new rule, CLI authority, usage and privacy boundaries.

## Capabilities

### Modified Capabilities

- `served-mcp-tools` adds permissioned turns, session continuity, cleanup and the public projection.

## Impact

Core shared turn types and permissions, the connector handler and input schemas, runtime session admission, CLI session setup and client tests. The existing catalog and turn journal support this without a storage migration. The served tool cannot deliver external memory messages or control another active session.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior

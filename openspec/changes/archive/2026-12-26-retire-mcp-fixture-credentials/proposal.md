# Proposal

## Why

The refused-refresh test installs a synthetic MCP login and ends without retiring it. A later Ubuntu test found a login for a new temporary project that reused an identifier and alias.

## What Changes

- Retire the exact synthetic generation after the failed refresh and verify the account is empty in `packages/kuru-connectors/src/mcp/tests/status.rs`.
- Distinguish the native accounts of unit-test fixtures by their private temporary paths in `packages/kuru-connectors/src/mcp_credentials.rs`. Keep the production account format and OAuth flow unchanged.

## Impact

The connector tests use the real platform store with isolated synthetic account names. A fixture cannot consume the next test's login after a directory identity is reused.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

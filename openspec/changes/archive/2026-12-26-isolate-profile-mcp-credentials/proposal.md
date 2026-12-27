# Proposal

## Why

The project identity and MCP alias were enough to pick a single native credential before local users were added. Two local users now have separate lock directories yet select the same native account. A logout or refresh can affect another user's generation, and the synthetic test namespace hides the collision.

## What Changes

- Bind a named user's account and its lock to the checked private leaf within the excluded data tree.
- Keep the original account for the default user. Never look for an existing user's credentials as a fallback for another user.
- Test the production derivation separately from synthetic fixture names and explain where to sign in.

## Capabilities

### Modified Capabilities

## Impact

This affects MCP OAuth account selection in kuru-connectors, the checked directory exclusion in kuru-platform, and local user documentation. No provider secret is needed for the new regression.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

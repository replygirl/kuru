# Proposal

## Why

Choosing a local user introduced a hard-link refusal for existing default
settings, and the SDK cannot override a remembered choice. Follow-up commands
can act on the wrong user's records. On macOS a restricted shell can also
see sibling records under a workspace that contains the shared data base.

## What Changes

- Load ordinary default settings linked by dotfile managers while rejecting
  settings that alias a named user's configuration.
- Let Rust hosts pin a validated profile and keep that choice through launch.
- Protect the enclosing data tree in macOS shell policies.
- Keep the chosen user explicit in actionable follow-up commands.

## Capabilities

### Modified Capabilities

- `rust-host` — specify local user selection at SDK launch.
- `local-user-profiles` — bind follow-up commands to the chosen user.

## Impact

Affects CLI configuration, account and maintenance guidance, the additive
Rust builder API, the SDK sample, retained filesystem checks, restricted
macOS shell policies and the corresponding tests and guides. No new
dependencies, account access, migration or release action.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior

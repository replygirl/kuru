# Proposal

## Why

People sharing one operating system account can currently reopen each other's conversations and apply the same grants by accident. Selecting a local user once, before workspace configuration or account access, keeps these everyday actions independent without requiring an existing user to migrate anything.

## What Changes

- Add a launch selector, a local profile report and an explicit command to remember a default. Show the active user in the terminal alongside the separate conversation profile.
- Keep existing memory and configuration in place as the default. Give each named user dedicated private state and personal configuration roots, retained across session and workspace changes.
- Keep workspace discovery and ordinary file tools outside every user's state. Keep approvals, sign-in and reviewed export confirmations with the selected user.
- Verify existing and fresh projects, concurrent terminals, local sign-in, independent session operations and refusal of ambiguous paths. Document the shared operating system account boundary.

## Capabilities

### New Capabilities

- `local-user-profiles` defines launch selection, storage ownership, visible identity and compatible defaults.

### Modified Capabilities

- `native-platform` supports a protected tree containing an exact private directory.

## Impact

The terminal launch and doctor paths, personal configuration capture, session header, share command, checked filesystem boundary, isolated native tests and public documentation. Use existing directory, configuration, credential, approval and memory interfaces. No model request, database migration, new credential backend or protocol change is required.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior

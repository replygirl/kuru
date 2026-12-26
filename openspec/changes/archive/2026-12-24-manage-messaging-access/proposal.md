# Proposal

## Why

A messaging account needs an explicit, reversible connection to one project. The person running Kuru must be able to rotate a token, inspect an invitation and redirect an existing session without exposing credentials, opening a provider or granting authority through a repository.

## What Changes

- Add local `kuru gateway` commands for native credential setup and removal, listing pending and approved access, pairing with a chosen workspace, revocation and named group access.
- Permit a local redirect only after showing the exact audience, selected project and destination session. Require an explicit answer against the current binding.
- Keep the private, locked account book and delivery window outside project files and separate from the native secret record. Reject incompatible records and stale handles.
- Reuse the platform identity and persistence APIs. Document disclosure, authorization, rotation, revocation and failures.

## Capabilities

### New Capabilities

- `gateway-administration` — local credential, access and audience management.

### Modified Capabilities

None.

## Impact

The `kuru` CLI calls `kuru-gateway` for account policy and native credential management. This local setup step adds workspace crate references and private records. It changes neither the project database nor provider discovery. Message transport and command execution from platform events are separate increments.

## Surfaces

- [x] interactive — command help, account listings and confirmation
- [x] deploy — native credential storage, checked private local records
- [x] integration — platform secret API and existing project session catalog
- [ ] agent-behavior

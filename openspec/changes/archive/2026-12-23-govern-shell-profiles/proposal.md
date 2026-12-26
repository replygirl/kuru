## Why

A shell approval currently carries the operating system user's process authority. People need to choose a smaller scope for some work, understand the decision before launch and know when a host cannot enforce it. The same decision must reach foreground, inline and background launches.

## What Changes

- Add `shell.profile`, `shell.network`, `shell.writable_directories`, `--shell-profile` and the person-only `/shell-profile` session control. Preserve unrestricted execution as the default.
- Review repository values before use and bind grants to the effective settings. Honor managed constraints and preserve original shell denial rules.
- Put a fail-closed dispatch gate after hook rewrites. A host without an enforcing backend refuses before command effects. Only a present person can approve one unrestricted attempt of the exact checked operation when policy permits it.
- Show the effective authority on tool descriptions, approvals and restrictive results. Document the release stages and precise unsupported state. Native enforcement and its live fixtures follow on each platform.

## Capabilities

### New Capabilities

- `shell-confinement` covers profile selection, trusted configuration, availability and explicit retry.

### Modified Capabilities

- `provider-tools` distinguishes unrestricted shell authority from separately requested OS confinement while retaining the finite inherited environment and existing cleanup guarantees.

## Impact

Core configuration and the public schema, connector permission and tool dispatch, session controls, terminal and command-line display, native command tests and both documentation sets change. Existing configurations, direct tools and hooks keep their current defaults. This stage adds no migrations, provider route, memory wire operation, provisioning, driver or service.

## Surfaces

- [x] interactive — launch, approvals and the session profile selector
- [ ] deploy
- [x] integration — protected tool dispatch and real shell outcomes
- [x] agent-behavior — bounded descriptions and authority evidence

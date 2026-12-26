# Proposal

## Why

A working npm launcher on one synthetic Unix target cannot establish installation on the other four supported operating system and architecture pairs. Each release should prove the selected client installs the checked native image and can use its terminal and embedded engine offline.

## What Changes

- Install locally prepared npm packages with the package-owned Node and npm pins from a private loopback registry on all five native installation hosts.
- Verify the downloaded inventory and installed executable bytes, then stop the registry. Exercise a cold demo conversation, a completed interactive terminal frame, exit status, and update refusal.
- Require the same checks for the selected release candidate before promotion and document the distinction between local acceptance and public availability.

## Capabilities

### New Capabilities

### Modified Capabilities

- `release-automation` — native npm installation and candidate acceptance on every supported release target

## Impact

Extend the existing package-owned delivery fixtures, application terminal tests and ordinary native and staged installation jobs. The test-only package helper uses the established target and candidate checks. No new CI job, publication grant, subscription credential or runtime dependency.

## Surfaces

- [x] interactive — terminal and command-line evidence through npm
- [x] deploy — native CI and staged publication gates
- [x] integration — package manager resolution and the signed candidate
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape

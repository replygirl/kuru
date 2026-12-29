# Proposal

## Why

The launcher uses five optional npm aliases that all resolve to prereleases
of the launcher itself. A clean npm 12 lock can represent those aliases, but
consumers must preserve the distinction between each installation name and
the underlying package. Our tests start a new project per target and do not
check that a teammate's lockfile works across operating systems.

## What Changes

Publish each native executable under its existing installation name with
the exact stable version of the launcher. Keep the platform filters and
offline behavior. Check and reconcile six public packages, publish the
launcher last, and prove that one unchanged lock selects the right binary
for each supported platform.

## Capabilities

### New Capabilities

### Modified Capabilities

- `repository-delivery` — Require exact native package names and portable lockfile installs.
- `release-automation` — Preflight and recover the launcher and each named platform package independently.

## Impact

Affects delivery packaging, launcher validation, updater ownership, registry
fixtures, native terminal acceptance, CI and installation and release guides.
The five new public names need one-time registration and GitHub Actions trust.
The main package, command, binary contents and historical releases stay intact.

## Surfaces

- [x] interactive — installed command and missing-package diagnostics
- [x] deploy — registry publication and verification in CI
- [x] integration — npm names, metadata, trusted publishing and lockfiles
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape

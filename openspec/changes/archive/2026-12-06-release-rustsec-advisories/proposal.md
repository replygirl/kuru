# Proposal

## Why

RustSec advisories published after the previous CI run block the signed release.
Update the affected dependency versions to clear the existing release gate.

## What Changes

- Update affected workspace pins in `Cargo.toml` and regenerate `Cargo.lock`.
- Adapt the read-only SQLite import connection to the updated progress-hook API.
- Refresh the Dolt archive writer dependency inventory in `bundle-build.yml`.
- Update the dependency audit documentation with the resolved releases.

## Impact

The release and native CI checks use the updated dependencies.

## Surfaces

- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [ ] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [x] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape

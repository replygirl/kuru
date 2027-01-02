# Proposal

## Why

The CI, maintainer and documentation tools have moved on from Kuru's pinned releases. Updating the pins together keeps the installed commands, workflow checks and release fixtures in agreement.

## What Changes

- Refresh mise in CI, the root mise.toml and mise.lock, hk.pkl, and immutable action pins in .github/workflows and the Homebrew workflow template.
- Update the archive, platform and delivery mise.toml tasks, delivery mise.lock and delivery tooling checks for the new versions. Regenerate cospec integrations with the pinned CLI.
- Update apps/kuru-docs/{mise.toml,mise.lock,package.json,package-lock.json} and packages/kuru-delivery/{mise.npm.toml,mise.npm.lock}. Keep the docs app on its VitePress 2 preview channel.
- Check platform assets, update the dependency audit and document any compatibility work. Refresh Rust and the memory engine toolchains with their consumers in separate changes.

## Impact

Maintainers and CI install the same locked tools and use the same documentation and delivery checks. Release permissions and publication triggers stay unchanged.

## Surfaces

- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [x] deploy — workflow execution, build and deployment tools
- [x] integration — upstream actions, package managers and tool command contracts
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape

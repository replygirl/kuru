# Proposal

## Why

Kuru ships a verified full Dolt engine with every application. The upstream release and the toolchain for building the Windows Arm64 archive have both advanced.

## What Changes

- Update packages/kuru-memory/support/dolt-assets.json with the measured upstream assets, Go module, ICU and reproducible Windows Arm64 pins.
- Refresh packages/kuru-memory/mise.toml and packages/kuru-memory/mise.lock for the Linux build host. Align build verification fixtures and contributor guidance with the checked inputs.
- Preserve the release and attestation check receipt and review storage and SQL compatibility.

## Impact

The private build mirror receives new archives. Installed applications still provision locally. Windows Arm64 continues to require matching clean builds from the Linux x64 job before a pin can ship.

## Surfaces

- [ ] interactive — a user-visible/interactive surface
- [x] deploy — bundled runtime and build dependencies
- [x] integration — upstream release evidence and native engine behavior
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape

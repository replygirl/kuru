# Proposal

## Why

Terminal users can change live selections or inspect configuration. They need an explicit action to pin one choice in a file and a clear warning when a remembered choice will be masked on relaunch.

## What Changes

- Expose `/config set` using the same validation and file publication as the shell command, plus an ordinary live switch.
- Preserve no-argument inspection. Explain next-launch overrides on ordinary picker and slash changes.

## Capabilities

### Modified Capabilities

- `command-registry` — distinguish the explicit edit from read-only inspection and surface precedence.

## Impact

Terminal commands, configuration source reporting, selection tests and documentation. No storage migration, new authority, command alias or remote request.

## Surfaces

- [x] interactive — configuration and selection commands
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

## Why

A selected shell policy is only useful when its operating system can enforce it. On macOS each shell process and its descendants need real restrictions before an approved operation can begin. A failed policy setup must be distinguishable from a program that ran and hit a permission error.

## What Changes

- Build an explicit macOS file, process and network policy behind the native platform boundary. Keep the unrestricted path intact. Bind checked private, workspace and configured locations to each restricted launch.
- Apply it inside the retained Unix group owner for ordinary, composer and background calls. Announce job startup only after the trusted launcher reaches the confined shell.
- Distinguish setup failure, a possible in-command denial and an ordinary nonzero exit. Keep profile evidence visible within the existing result allowance. A person may knowingly approve one unrestricted retry of the same checked operation.
- Exercise real macOS files, listeners, permission reviews, cancellation, cleanup and packaged binaries. Document the resulting boundary and limitations.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shell-confinement` gains macOS kernel enforcement, verified startup and disclosure of possible prior effects.

## Impact

The platform launch boundary, connector shell operation and job result projection, terminal and packaged acceptance fixtures, repository guide and tool documentation change. Existing ownership, trusted configuration, managed locks, permission decisions and memory records remain in place. This change introduces no service, new installation requirement or persistent private schema.

## Surfaces

- [x] interactive — one-time retry warnings after possible partial effects
- [x] deploy — exercise the installed binary and its updated replacement
- [x] integration — real macOS kernel restrictions and process ownership
- [x] agent-behavior — restricted tool descriptions and bounded effect reports

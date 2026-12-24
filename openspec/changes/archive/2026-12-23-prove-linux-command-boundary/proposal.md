## Why

A restrictive Linux shell needs to withhold private descendants of writable directories on ordinary machines. Kernel support varies by host. We need to exercise the native boundary on both Linux architectures before any application command can rely on it.

## What Changes

- Add a Linux-only test-support launch boundary in the native platform package. Require kernel enforcement and startup confirmation before a fixture command is admitted.
- Check writable and private directories, aliases, process ownership and local listeners from the command and a descendant. Exercise an unprivileged launch on the real host.
- Keep production dispatch unchanged. Record unavailable host facilities explicitly and retain the refusal path.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `native-platform` gains an isolated Linux launch proof for a restricted process tree.

## Impact

The platform package gains Linux-only test-support dependencies pinned in the workspace, a fixture role and native integration tests. There is no change to a production command, public configuration, service, authentication or storage format. The workspace lockfile's feature union adds two existing crates to the native ZIP writer closure, so the bundle-build workflow cache inventory lists them. This proof grants no new host privileges and changes no host policy.

## Surfaces

- [ ] interactive
- [x] deploy — keep the ARM64 engine cache key's crate inventory complete
- [x] integration — verify Linux kernel policy on real file and socket operations
- [ ] agent-behavior

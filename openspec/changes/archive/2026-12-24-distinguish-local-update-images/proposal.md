# Proposal

## Why

A test executable carries debug data, test helpers and coverage instrumentation. A stripped development build with the embedded engines reached 156,759,512 bytes on macOS, so packaging it as a 128 MiB release failed before a single runtime assertion. Windows also applies the incoming archive ceiling to the running program, preventing a larger developer build from updating to an ordinary release.

## What Changes

- Bound the locally running Windows image and its exact recovery copies separately from an incoming executable. Check replacement length on the source, request and recovery paths. Preserve the existing limits on archives, downloads, package inputs and every replacement.
- Keep full install, offline chat, update and reopen acceptance on every explicitly selected executable. In normal test and coverage runs exercise the checked private developer executable directly, including the storage, account, profile and update paths. Verify publication using a separate, bounded candidate. Report these results separately from shipping acceptance.
- Use distinct input and output images in the Windows source update test. Document how to run the native proofs.

## Capabilities

### Modified Capabilities

## Impact

Windows update bookkeeping, application integration tests and development instructions. The installed archive format, older clients and release gates remain unchanged.

## Surfaces

- [ ] interactive
- [x] deploy — native update and release acceptance
- [ ] integration
- [ ] agent-behavior

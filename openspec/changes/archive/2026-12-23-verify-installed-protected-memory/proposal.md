# Proposal

## Why

A project reopened on an updated executable must still be able to use its native memory key. In-memory key fixtures cannot prove identity and credential access when a separate installed program replaces the original.

## What Changes

- Extend the ordinary `tests/embedded_runtime.rs` fixture with a synthetic, test-only service in the actual OS credential store. Keep its fixed namespace distinct from all application services and delete only the generation created for this test.
- Create a new sealed store offline, admit two installed sessions concurrently, retire the owner, replace the executable, then reopen the same store with the OS credential. Check that the same word can still be found without giving a key to either command.
- Require this path in native CI and document local opt-in for environments with a working desktop keychain. Keep direct staging acceptance and both original unsealed cold runs unchanged.

## Impact

The changes touch `kuru-platform/src/secret.rs`, `kuru-memory` sealing and owner test support, a test-support-only `kuru` executable and developer guidance. The ordinary build retains both original unsealed cold starts. The extra sealed run exercises a real desktop keychain only in native CI or by explicit local opt-in. Production dispatch, native services, release actions, configuration and installation limits stay unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — packaged binaries, local loopback inference, isolated real credential and engine
- [ ] agent-behavior

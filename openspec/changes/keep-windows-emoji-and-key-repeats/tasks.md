# Tasks

## 1. Show the defects

- [ ] 1.1 Add ConPTY tests for an emoji and for held keys, and verify a Windows CI job fails on both.

## 2. Keep emoji and repeats

- [ ] 2.1 Remove the release of half a character in `packages/kuru-platform/src/windows/console_input.rs`, and verify the emoji test passes.
- [ ] 2.2 Read the final repeat count and deliver every press, and verify the held-key test and a merge during a read in the native console fixture.
- [ ] 2.3 Update `docs/interface.md` and verify the docs checks pass. The archive commit follows this one.

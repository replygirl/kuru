# Tasks

## 1. Show the defects

- [x] 1.1 Add ConPTY tests for an emoji and for held keys, and verify a Windows CI job fails on both.

## 2. Keep emoji and repeats

- [x] 2.1 Remove the release of half a character in `packages/kuru-platform/src/windows/console_input.rs`, and verify the emoji test passes.
- [x] 2.2 Read the final repeat count and deliver every press, and verify the held-key test and a merge during a read in the native console fixture.
- [x] 2.3 Update `docs/interface.md` and verify the docs checks pass. The archive commit follows this one.

## 3. Keep working where the console refuses input writes

- [x] 3.1 Use the count already seen when the console refuses the menu record, open `CONIN$` for reading and writing, and verify both with native fixtures and the real application.

# Tasks

## 1. Show the defect

- [x] 1.1 Add ConPTY tests that type characters and key records, and verify a Windows CI job fails on the missing punctuation.

## 2. Keep Alt-code characters

- [x] 2.1 Add a console input reader in `packages/kuru-platform/src/windows/console_input.rs` that waits for input and recognizes an Alt code, and verify it in the native console fixture.
- [x] 2.2 Use it for the Windows event stream in `apps/kuru-tui`, and verify the tests from 1.1 and the existing terminal tests pass.
- [x] 2.3 Update `docs/interface.md` and verify the docs checks pass. The archive commit follows this one.

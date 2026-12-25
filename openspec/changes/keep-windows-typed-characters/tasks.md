# Tasks

## 1. Show the defect

- [ ] 1.1 Add ConPTY tests that type characters and key records, and verify a Windows CI job fails on the missing punctuation.

## 2. Keep Alt-code characters

- [ ] 2.1 Add a console input reader in `packages/kuru-platform/src/windows/console.rs` that waits for input and recognizes an Alt code, and verify it in the native console fixture.
- [ ] 2.2 Use it for the Windows event stream in `apps/kuru-tui`, and verify the tests from 1.1 and the existing terminal tests pass.
- [ ] 2.3 Update `docs/interface.md` and verify the docs checks pass. The archive commit follows this one.

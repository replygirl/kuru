# Tasks

## 1. Linux clipboard fixture

- [x] 1.1 Scope the assertion lints to the existing test-support module in `packages/kuru-platform/src/clipboard/linux.rs`. Compare Linux-target Clippy before and after, lint the clipboard reader without test support and verify the test sources are unchanged.

## Evidence

- From macOS, `mise exec -- cargo clippy -p kuru-platform --lib --test clipboard --locked --target x86_64-unknown-linux-gnu --features clipboard,test-support --message-format short -- -D warnings` reported 19 errors in the private fixture before the change, starting at line 35. The same check passed after the change.
- Linux-target library Clippy with only `--features clipboard` passed. The package formatting check passed. The fixture body, integration tests and lint configuration were unchanged.
- Native X11 execution requires a Linux host and remains with CI.

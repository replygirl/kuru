# Tasks

## 1. Exercise unavailable and conflicting shortcuts

- [x] 1.1 Use Alt+X for the unavailable parts picker in `bindings/tests.rs`, check the Alt+V conflict separately and run the binding tests to verify that both unavailable actions preserve the draft and a collision preserves the prior mapping.

## Observed checks

The original fixture failed while configuring Alt+V because both picker and dictation owned it. On macOS, 25 binding and dictation tests passed after the correction. They include unchanged text after unavailable actions, editing with Shift+Backspace, and rejection of the duplicate command while retaining the previous mapping. Formatting passed. Native Windows and Linux run in CI.

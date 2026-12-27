# Tasks

## 1. Mixed receiver edits

- [x] 1.1 Add a Git fixture for a modified test alongside an ambiguous method. Reproduce the omitted callers and keep a full run for an empty selection.
- [x] 1.2 Recover the callers without following every use of a common name. Verify the real gateway change, the historical receiver cases and representative PR diffs.
- [x] 1.3 Document the detection rule and run the selection tests, formatting, tooling and documentation checks.

## Local evidence

- The isolated Git fixture initially ran only `edited`. With the change it
  also selects `live_record` in the neighboring source file and `via_store`
  through `self.snapshot()`. The bare call, a different receiver in a
  helper and the same method name outside the directory stay out. A method
  edit alone still requests the full package when the first trace is empty.
- Compared the filters at `3f27bc27d` and in this change for 28 diffs
  across the TUI, memory and runtime. All three broad fallbacks and every
  previous match were preserved. Three comparisons added six names in
  total. The gateway change `c496403b8..1aee155fe` grew from 39 to 42,
  including both store tests that had been omitted.
- On macOS Arm64 all 31 repository-validation tests passed. Formatting,
  tooling, host delivery Clippy and the docs build and link checks passed.
  Native hosted checks run separately on the pull request.

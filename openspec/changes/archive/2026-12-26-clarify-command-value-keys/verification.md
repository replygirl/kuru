# Verification

## 1. Command palette [critical]

- [x] 1.1 @regression (agent) show a known mode prefix in the terminal with no value selected -> At 80 columns the uncorrected `/mode dia` frame offered Accept with 0/1 selected and Enter reported an unknown framework. The new regression failed on that footer, then passed with the Send hint.
- [x] 1.2 @integration (agent) render and use distinct send and accept bindings before and after navigation and completion -> The split-key test also caught Alt+T inserting `t`. All 23 binding and palette cases passed after the fix. Ctrl+T submits the filled draft and Alt+T fills a highlighted suggestion without submitting.
- [x] 1.3 @manual (agent) exercise the interactive command palette with real PTY input -> Both native palette PTY tests passed. In a separate 80 by 24 offline demo I saw `↵ run as typed`, Down changed it to `↵ accept`, Enter filled `/mode dialogical` and restored the first hint, and Escape left the filled draft intact. The session exited with no turn.
- [x] 1.4 @integration (agent) check documentation, formatting and Rust lint -> Rust formatting for the terminal crate, host and Windows x64 all-target Clippy with warnings denied, and `mise run docs:check` including the site build and public links passed.

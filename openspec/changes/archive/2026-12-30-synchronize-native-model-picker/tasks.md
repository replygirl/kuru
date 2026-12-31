# Tasks

## 1. Observe the completed reply

- [x] 1.1 Use completed frames in `apps/kuru-tui/tests/windows_terminal.rs`. Check the reply marker against the captured frame and the pre-turn model text, exercise chat and picker navigation on a real PTY, lint the Windows target and track the native run on the PR.

## Evidence

- In GitHub Actions job 163698942749 the final frame shows a completed reply and no model picker. The old marker matches the always-present offline demo banner and the persisted model. The new marker set matches the reply frame and excludes the banner and a busy composer.
- Three isolated macOS PTY runs at the same 130 by 38 dimensions reproduced the early match on the initial screen. Each then completed chat, the F2 model change, explicit effort change, F3 default choice and F4 mode selection using the new waits. The existing native chat/navigation test, Windows-target Clippy and formatting passed.
- The host PTY cannot exercise ConPTY. Verify the Windows run for the updated PR before merge.

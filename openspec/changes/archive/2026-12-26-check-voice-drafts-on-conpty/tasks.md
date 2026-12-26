# Tasks

## 1. Test the existing behavior

- [x] 1.1 Require the real cursor or completed PTY frame after each nonempty draft, including the focus change while a response finishes.
- [x] 1.2 Run all three private-device voice PTY scenarios. Check the Windows integration target with the pinned cross-target lint tools where possible.

## Observed checks

The three macOS PTY voice cases passed with the nonempty draft checks, including a playback response arriving while the terminal was unfocused, retained text after two device failures and export after a hook rewrite. The full Windows x64 `windows_terminal` integration target passed Clippy with all features and warnings denied. Native ConPTY execution requires the Windows runner.

# Verification

## 1. Generate notes for a large documentation set [critical]

- [x] 1.1 @regression (agent) Build the notes context from a committed snapshot with large guide bodies -> Before the fix, two 56,000-byte detail sections caused `large_guides_keep_each_introduction_and_the_exact_source_paths` to fail with `release notes context exceeds limit`. After the fix it passed, preserving both introductions, the last short guide and the commit-qualified paths.
- [x] 1.2 @integration (agent) Run delivery notes tests through the pinned Communiqué binary and loopback endpoint -> All 14 release notes tests passed through the delivery task, including a second focused run against the final guidance. The pinned Communiqué binary read the selected file and submitted notes on loopback. The oversized mandatory input, oversized output and dirty tree refusal tests passed.
- [x] 1.3 @runtime (agent) Run the corrected generator on the actual v0.13.0 source history with a local compatible endpoint -> On macOS a temporary fixture ran the corrected generator and pinned client on a clean checkout of `ad47effb48d5bb9a3fe901432be9afa4b68bd188` with its original product text. Git reported 219 commits after `v0.12.0`. All six guide paths and the requested SHA fit in 5,480 bytes of context. The local compatible endpoint saw two requests, including the framework file response. The output preserved the fixture Markdown. This test used a synthetic key and disabled GitHub context. Live generation requires a fresh Release.

## 2. Repository checks

- [x] 2.1 @integration (agent) Run delivery checks, formatting, docs checks and strict Cospec validation -> The delivery suite passed 546 tests. Its four opt-in Homebrew, npm, pnpm and published update checks were excluded from the ordinary suite and are unrelated to note selection. Delivery Clippy, formatting, tooling, docs build and links, strict change validation and `git diff --check` passed. The hosted run on the previous implementation remains separate.

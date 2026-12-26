# Verification

## 1. Retain storage boundaries [critical]

- [x] 1.1 @regression (agent) run isolated CLI settings checks before and after the correction -> local_user_selection_preserves_old_paths_and_rejects_redirects reproduced the single-link error and passed after the fix with ordinary links, a dangling symlink, an explicit override and genuine cross-user aliases. Both directories tests and the isolated doctor test passed on macOS.
- [x] 1.2 @integration (agent) open the sample host with a different remembered selection -> the sample resumed its original session while the terminal still selected Robin, whose deliberately invalid configuration remained inactive. The separate invalid-name test refused preparation without creating a data directory.
- [x] 1.3 @integration (agent) run macOS read-only and workspace-write commands over a covering exclusion -> the platform test initially returned state/nested/current instead of state. After the correction both restrictive profiles read an ordinary file, blocked direct and linked reads and writes, and kept the selected, original and sibling test files unchanged.

## 2. Follow-up actions

- [x] 2.1 @e2e (agent) use CLI follow-up instructions with named and default overrides -> with Ash remembered, Robin and explicit default received separate sign-in, trust, sealing and purge guidance. Copying the incomplete purge with a fallback base in the environment exited 2 without creating state. Project and personal purge checks also passed.
- [x] 2.2 @integration (agent) check affected code and documentation -> Rust formatting, Clippy with warnings denied for the affected libraries, binaries and integration tests on macOS and the Windows target, `mise run lint:tooling` and `mise run docs:check` passed. The docs check built the site and verified local links and anchors.

## Scope of the checks

On macOS, 12 targeted CLI tests, two directory tests, one doctor test and
six platform filesystem tests passed. The SDK fixture used a loopback
provider and the account cases used isolated signed-out directories.
The Windows target was checked with Clippy. Native Windows and Linux
execution and whole-suite coverage remain for CI.

The integrated profile snapshot had seven unrelated runtime compile
errors. Application checks used the preceding control and turn-dispatch
correction in five runtime files. Those edits belong to the earlier
change and are excluded from this profile fix.

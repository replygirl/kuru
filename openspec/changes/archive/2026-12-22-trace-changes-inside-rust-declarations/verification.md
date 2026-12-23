# Verification

## 1. Selection [critical]

- [x] 1.1 @integration (agent) edit a field or variant next to an unrelated changed test and edit a free helper sharing a method name -> Before the fix the fixture selected `plain receiver` for the free helper, and `edited_case` alone for a mixed change. The same fixture now selects only `plain`, then `edited_case inspect layout width` and the consuming crate's `render` case.
- [x] 1.2 @regression (agent) compare local and workspace traversal on proposed trees and rerun delivery checks -> The exact 389faeeb to bb72e428 diff still selects three ConPTY callers and the backup refusal case. Replaying e71de9e3 to 0f51d669 cut terminal matches from 373 to 111. The host delivery suite passed 506 with two ignored. Delivery lint, tooling and documentation checks passed.
- [~] 1.3 @runtime (agent) observe the GitHub Actions pull request workflow on Ubuntu, Windows and macOS -> defer: GitHub Actions evaluates the archived commit after push. Check every scheduled native job and the required gate before merge.

# Verification

## 1. Integration callers [critical]

- [x] 1.1 @regression (agent) Run the selector fixture before and after the edit -> A test fixture changed the body of panel(), reached from a public draw(). Another file defined its own draw(), render() and snapshot(). The old selector returned only the edited anchor. The fix selected anchor, direct and via_helpers. It excluded the receiver-only call and the unrelated file, and the version without the anchor still ran the whole owner.
- [x] 1.2 @integration (agent) Compare the actual #537 diff and coverage of the existing visual cases -> With the exact cd61f3378 to f022ffd7a diff, the app gained 18 filters and retained all 88 previous ones. Two real batches passed 88 tests on macOS including the 16 rendering checks and the runtime relationship display. The frame profiler stayed ignored and 17 Windows-only cases were absent. The docs-only test in the same file stayed out. The #536 diff still selected its two original filters.
- [x] 1.3 @integration (agent) Check delivery behavior, lint and documentation -> All 543 active delivery tests passed on macOS, with four ignored. Both the real Git selection test and PR planner ran. Rust and tooling format, host and Windows-target Clippy, shell and workflow lint, repository validation, the docs build, links and content checks all passed.
- [~] 1.4 @runtime (agent) Observe this branch on GitHub Actions Ubuntu -> defer: the hosted PR run needs the pushed branch. Local execution used macOS. No CI permissions or job requirements changed.

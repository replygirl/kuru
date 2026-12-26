# Verification

## 1. Trustworthy revision history [critical]

- [x] 1.1 @regression (agent) Compare learned values and their undo with the CLI -> The pre-fix CLI reported zero changes. The same values-only undo now reports two removals, attributed to the part and mode respectively. The owner filter reports just its threshold. Separately, an actual dream, restart and undo in the runtime returned one changed threshold for part a.
- [x] 1.2 @regression (agent) Confirm a wording revert and read the same sequence's edits -> The pre-fix terminal revert left one edit. The same sequence now has two edits with the person and replaced wording in the newest entry. The provider-free CLI case retained the previous marker under --keep and stale confirmation, then matched the new edit revision to the successful replacement receipt.
- [x] 1.3 @integration (agent) Exercise plain and sealed stores, current and older state, and invalid history -> Eight focused memory cases passed. Both plain and sealed history retained the prior edit and recorded the replaced text at the compensating revision. The exact new wording qualified for correction and the superseded one did not. Restored, retained and forgotten sequences gained no markers. Stale confirmations preserved the history. Missing values, malformed inputs, changed fields and limits were checked separately.
- [x] 1.4 @e2e (agent) Inspect changes and confirm a selective revert from the terminal -> The real revision browser and the typed-label test passed. I inspected the 120×36 and 80×24 frames. Learned range showed its owner with no note-revert action, selecting the note again enabled preview, and the receipt and stored wording matched. The private conversation remained absent.
- [x] 1.5 @integration (agent) Check the private protocol and documentation -> The private protocol pin adds only learned_value and the 2.44 version. The non-regenerating contract check passed. The public guide and reference describe both behaviors. mise run docs:check passed, including the build, links and anchors.

## Local checks

The targeted CLI and native terminal cases failed first against the previous implementation. After the fix, 8 memory checks, the runtime experience case, the typed-label check, 2 CLI cases and the native terminal case passed on macOS. A further run selected the learned parameter at both widths and confirmed the note-only action disappeared until selecting a note again.

Rustfmt on changed Rust files and `git diff --check` passed. All-feature, all-target Clippy with warnings denied passed for the memory, runtime and app packages on the host and targeting x86_64-pc-windows-msvc. These checks also covered the preceding private development read. The app terminal fixture passed host lint again after adding the two-width assertion.

All databases and provider fixtures were isolated. Live accounts were outside the test scope. Full instrumented coverage and native Windows behavior remain CI checks.

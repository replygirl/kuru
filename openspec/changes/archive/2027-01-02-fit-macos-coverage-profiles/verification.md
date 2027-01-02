# Verification

## 1. Bounded coverage [critical]

- [x] 1.1 @runtime (agent) Inspect real GitHub macos-latest coverage jobs on the two dependency revisions -> [Before](https://github.com/replygirl/kuru/actions/runs/53259878927) and [after](https://github.com/replygirl/kuru/actions/runs/53279770449/job/165000369082), macOS partition 2 produced 2,294 raw files. Bytes grew from 4,107,043,984 to 4,324,806,952. The latter exceeds 4 GiB despite all 1,241 assigned tests passing. Checked the artifact digests before reading their receipts.
- [x] 1.2 @equivalence (agent) Replay assignments from the macOS runner ledger with four and eight partitions -> Replayed the same assignment over 4,818 distinct listed tests across 114 executables. Four buckets held 1,188 / 1,241 / 1,209 / 1,180 cases. Eight held 620 / 610 / 594 / 595 / 568 / 631 / 615 / 585. Each case appeared once and retained its original bucket modulo four.
- [x] 1.3 @integration (agent) Check partition configuration, workflow contracts, action lint and verified merges -> The new count and matrix tests failed on the original configuration. Updated the offline policy regression fixture to rename the new array axis. All 550 delivery tests passed, including merge and invalid evidence cases. Host and Windows target Clippy, code format, actionlint and tooling lint passed.

## 2. Hosted scheduling

- [~] 2.1 @runtime (agent) Check the next main run of the native workflow on macos-latest -> defer: This native workspace matrix runs on main or a merge group. Check all eight receipts, the line gate and installation there.

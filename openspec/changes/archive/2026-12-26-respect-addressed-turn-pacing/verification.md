# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Direct requests to one peer while another has a buildup and a hold -> Reproduced a rise from 0.125 to 0.625 on a directed request. With the admitted plan, the unaddressed peer now recovers and records no withholding.
- [x] 1.2 @integration (agent) Compare actual limits, holds and resumed decisions with a direct request -> All 16 condition and participation tests passed on macOS, including actual withholding, held and released states and reopening the store.
- [x] 1.3 @equivalence (agent) Check the mode behavior revision and the published guidance -> The condition revision alone changed. Four condition checks, both mode-version tests, core and runtime Clippy and the documentation checks passed. Native CI and workspace coverage remain pending.

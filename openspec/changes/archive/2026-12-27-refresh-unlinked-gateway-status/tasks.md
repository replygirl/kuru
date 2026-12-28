# Tasks

## 1. Keep live status current during checked replacement

- [x] 1.1 Add deterministic real-publication regression coverage and include the command verb in test diagnostics. Observe the original failure on Windows and preserve the later verification checks.
- [x] 1.2 Classify the strict Windows denial narrowly and consume it only in the existing status refresh. Verify a displaced file can never be admitted by the marker, the fresh result is checked and two attempts remain the limit.
- [x] 1.3 Verify the CLI case, gateway and native filesystem checks and record the Windows and host evidence separately. The archive commit follows this one

## Evidence

On the [pre-fix Windows x64 run](https://github.com/replygirl/kuru/actions/runs/52186889763/job/161377343066), publishing over the held Slack report before sizing reproduced the pending-deletion denial. The two existing report tests passed. The [earlier Windows Arm64 command failure](https://github.com/replygirl/kuru/actions/runs/52180181307/job/161356041719) had the same diagnostic. The old command helper did not name the verb, so that run alone cannot identify the exact failing read.

After the fix, the [native checks](verification.md) exercised both Windows architectures for the filesystem change. Windows x64 also ran the status reader and the original disclosure command. The Arm64 app runs in the full suite on main.

On macOS Arm64, two platform tests and nine gateway unit cases passed along with the disclosure command. A separate run of all 23 selected filters passed eight unit tests and fifteen CLI tests. Clippy passed for both packages on the host and the Windows x64 target and for the platform package on the Windows Arm64 target.

# Verification

## 1. Pull request filters

- [x] 1.1 @integration (agent) Run the isolated filter and PR planner tests in kuru-delivery on macOS -> Both passed. The original runner selected only added_case. It now also selects through_probe, excludes the qualified call and the other file's namesakes, and keeps the full owner when no test initially matches.
- [~] 1.2 @runtime (agent) Observe the selected tests on GitHub Actions Windows x64 and Arm and check the required gate -> defer: This local change has no hosted run yet.
- [x] 1.3 @integration (agent) Replay 0f2a9c9e2 to 76eb794fb through pr-impact.sh and check pr-tests.sh --count with the workspace results -> The platform selection grew from 42 to 46 filters, adding all four missing callers including lpac_withholds_files_and_local_endpoints_from_both_generations. The parser-only test stayed out. Five paired local runs of the package selector took a median 0.51 seconds before and 0.52 seconds after.

# Verification

## 1. Cold builds and installation [critical]

- [x] 1.1 @regression (agent) Compare the two resolved app test commands and run the offline installation and update on macOS -> Both resolved commands on macOS arm64 gained the same runtime override. All ten embedded cases passed, including the fresh offline installation and update. The ordinary package path reran the exact compiler metadata case successfully.
- [x] 1.2 @integration (agent) Run the PR planner, workflow tests, lint and documentation checks -> The change selected app and delivery tests on all three PR systems. The full PR plan also selected the app. Three workflow cases passed, including gate and publication ordering. Windows-target app lint, tooling including actionlint, formatting and docs checks passed.
- [~] 1.3 @runtime (agent) Check the Windows app suite and Ubuntu instrumented install in GitHub Actions -> defer: native Windows terminals and the instrumented Ubuntu install require hosted runners. Windows jobs 160849622362, 160903923881, 160902335057, 160903813849 and 160913016150 reached 60 minutes in terminal tests before this change.

# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Run the failing inventory and merge scenarios with the gateway present -> Ubuntu PR job 160702228338 expected eight and saw nine. The instrumented inventory and gated merge tests now use WORKSPACE_PACKAGES and the fixture case count. Both counted all nine members and all 45 cases on macOS.
- [x] 1.2 @unit (agent) Exercise invalid and missing evidence -> All 25 coverage orchestrator tests passed with the gateway present, including partition failures, missing evidence and package drift. Host all-target, all-feature delivery Clippy passed with warnings denied.

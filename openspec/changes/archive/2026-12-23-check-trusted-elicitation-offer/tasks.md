# Tasks

## 1. Verify the live request

- [x] 1.1 Reproduce the mismatch with the isolated peer in `tests/trust.rs` and check selector coverage for the original change.
- [x] 1.2 Assert the exact offered capabilities, rerun the peer and check formatting.

## Local evidence

The trusted direct-command fixture failed at its exact initialize comparison on 50c74d75. The request included form and URL elicitation alongside roots. Both `pr-impact.sh 50c74d75^ 50c74d75 apps/kuru-tui` and the workspace import pass selected `direct_tools_keeps_stdout_json_and_reports_filtered_failed_stdio`. After correcting the expected capabilities, that case passed on macOS with the isolated peer in all four command paths. `mise run format:check` passed. Native Linux and Windows execution remains with CI.

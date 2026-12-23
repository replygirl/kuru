# Verification

## 1. Selecting a changed wire request [critical]

- [x] 1.1 @integration (agent) pass real Git trees to the PR filter runner -> The Git tree regression reproduced the missing consumer filters before the fix. The revised runner delivered both old and new exact method names, matched an unchanged method with edited parameters, skipped the unrelated field and prefix, and kept the full local fallback.
- [x] 1.2 @e2e (agent) replay real connector and earlier PR changes through the shipped scripts on macOS -> The tool metadata edit now selects both native transcript checks and the dependent CLI fixture. Ten historical workspace comparisons kept all 5,985 existing names and added 14. Both planning and filtering fixture suites, format, lint, shell and workflow checks, repository validation, docs build and links passed.

## 2. Hosted checks

- [~] 2.1 @runtime (agent) observe the GitHub Actions PR plan, Linux delivery validation, macOS and Windows checks and required CI gate -> defer: Hosted runners require the pushed head. Check the PR planner and gate on that revision before merging. Native application jobs remain on the dependent stack and main.

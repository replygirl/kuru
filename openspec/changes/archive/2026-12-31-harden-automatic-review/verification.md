# Verification

## 1. Exact effects [critical]

- [x] 1.1 @regression (agent) Drive equivalent edit and replacement arguments through the host -> Reproduced identical missing operation fields with the same combined arguments. Both host dispatches now reach the reviewer with distinct file_write and file_edit operations and unchanged family and arguments.
- [x] 1.2 @regression (agent) Exercise protected names, shell syntax, aliases and executable variants -> There was no human prompt on the original protected shell case. All protected names, interpreter syntax, executable variants and aliases in the regression now prompt without calling the reviewer. The existing simple ls control remains eligible.

## 2. In-flight decisions [critical]

- [x] 2.1 @regression (agent) Change settings during a decision and check partial usage on second-pass failures -> Reproduced a partial total of 41 input and 2 output tokens on failure. Tests now pass for failure, expiry, rapid Explicit and Auto changes, and complete two-pass totals. The last generation check and history append share the lock used to publish settings.
- [x] 2.2 @integration (agent) Run connector suites and lint -> Passed 22 permission tests, 68 tool tests, connector lint, formatting and docs checks on macOS Arm64. The tests include human-only unrestricted retry, saved grants and shell profiles.

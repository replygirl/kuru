# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Inspect both native partition task definitions with the delivery test -> The exact comparison failed against the three-input expectation. All ten tests in powershell_diagnostics passed on macOS with the corrected four-input contract and existing supervisor checks.
- [x] 1.2 @integration (agent) Import the pinned model offline, reuse it in offline mode and check the guides -> The documented speech task imported the pinned 29,889,227 bytes with --archive and --offline. A second offline preparation without a source succeeded and cmp verified the original bytes. Docs checks passed. Cross-target release builds were outside this local check.

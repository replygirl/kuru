# Tasks

## 1. Store fixtures

- [x] 1.1 Return errors for both unexpected cases in the store test module, remove its lint exemption and verify the question round trip, released-stage rejection, unchanged commit-message reader inventory and memory lint.

## Observed checks

The original inventory failed on macOS with eight schema-upgrade queries from the store fixtures. The unchanged inventory passed after removing the module exemption, alongside the public question checkpoint and released-stage refusal tests. The original PR selection includes the failing test. Package formatting and all-target Clippy for the host and the Windows MSVC target passed. Native Windows and Linux execution remains with CI.

# Verification

## 1. Build and update boundaries [critical]

- [x] 1.1 @regression (agent) Exercise the previously rejected 268,549,960-byte compiler input and the independent upper bound -> The extracted original check rejected 268,549,960 bytes at 268,435,456. The updated regression passed with that image, 1 GiB, zero and 1 GiB plus one checked against the independent bound.
- [x] 1.2 @integration (agent) Exercise archive, bootstrap and updater checks on each side of the transition budget -> On macOS arm64 the published v0.13.1 updater rejected a 129 MiB expanded fixture and preserved the old hash. The new bootstrap and the installed transition updater each accepted the same fixture byte for byte. Delivery tests rejected oversized staged and retained ZIPs and trailing gzip streams. Native PowerShell and Windows helper recovery run in CI.
- [x] 1.3 @e2e (agent) Package the native release and run previous-release acceptance -> The previous-release task installed the real 123,546,592-byte arm64 CLI from a synthetic v0.13.2 package using unmodified v0.13.1. The transition CLI passed voice check and all 10 release embedded-runtime tests passed with offline memory after update.

## 2. Build quality

- [x] 2.1 @runtime (agent) Run the app fixture with test line tables, verify private copies and exercise workflow selection -> All 10 macOS embedded-runtime tests passed both ordinarily and with LLVM instrumentation and line tables. The raw instrumented CLI was 269,014,008 bytes and the verified private copy was 178,429,048 bytes. Merged profiles included CLI and updater execution. Workflow tests passed locally. CI owns the full workspace 95% gate.
- [x] 2.2 @benchmark (agent) Compare the release profile and estimate the fitting context prefix -> Twelve macOS arm64 runs each selected the same 57 of 64 messages at 125,843 tokens. Median selection took 128 ms during another build. The isolated profile comparison measured 90 ms versus 228 ms. The new release package was 87,600,073 bytes compressed and 123,559,936 expanded.
- [x] 2.3 @integration (agent) Run formatting, docs and package checks -> 548 delivery tests passed on macOS arm64. Host and Windows delivery Clippy, repository formatting, tooling lint, docs build, links and anchors passed. Native Linux and Windows execution remains with CI.

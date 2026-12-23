# Verification

## 1. Bounded native installation [critical]

- [x] 1.1 @regression (agent) prepare the real test executable and run packaged installation and update with offline memory -> Ubuntu 158802998769 failed at 134,888,960 bytes with the original build. On aarch64 macOS all eight cases passed with the pinned LLVM environment at 108,738,952 bytes, including the nonempty child profile check and both offline conversations. The ordinary optimized test package also passed all eight cases.
- [x] 1.2 @integration (agent) measure the selected test build and compare the artifact and compilation cost -> On aarch64 macOS the private uninstrumented input fell from 110,740,232 to 106,102,552 bytes. Cargo test compilation took 1m46s and 3m42s respectively at one build job with differing cache state. The instrumented compile also took 3m42s. Only opt-level changes for the two packages. The assertion and overflow settings are inherited.

## 2. CI

- [~] 2.1 @e2e (agent) exercise the same native packaging path with coverage instrumentation on Ubuntu -> defer: Ubuntu requires the hosted pull request runner. The real Git planning fixture distinguishes adding and removing profile settings from narrow dependency additions. Workflow, lint and formatting checks passed locally. Hosted acceptance is required before merge.

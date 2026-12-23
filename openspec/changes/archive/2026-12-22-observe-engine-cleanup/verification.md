# Verification

## 1. Engine version and cleanup [critical]

- [x] 1.1 @unit (agent) feed a bounded probe in parts with paused time, then leave a pipe quiet -> Local macOS. Paused-clock bounded pipe accepted three separate reads and EOF over three silence intervals and expired after one quiet interval. Only received data and EOF advanced the initiating open.
- [x] 1.2 @integration (agent) run actual full-Dolt provisioning, version refusals and cancellation fixtures -> Local macOS. All 14 focused tests passed. Bundled Dolt installed offline, a verified warm cache reopened, overlong and incorrect versions and silent children failed, and caller cancellation or executor destruction retained the stage until reap.

## 2. Pool and supervisor retirement [critical]

- [x] 2.1 @unit (agent) advance controlled clocks over falling pool counts, stalled siblings and draining logs -> Local macOS. Paused clocks verified that a falling count permits a drain beyond two silence intervals while a quiet sibling expires. Zero remaining did not substitute for closure and a fluctuating count made no fresh progress. The advancing final log survived its quiet sibling and the stalled reader released its pipe.
- [x] 2.2 @integration (agent) exercise native shutdown, pool closure, candidate fencing and supervisor recovery -> Local macOS. The 62 focused tests passed, including real SQLx group admission and canceled connection disposal, retained reaper and lease after observation error, private parent loss, port takeover retries, refusal against a foreign Dolt, exact candidate session absence before rename and refusal to delete while a session survived. A released schema with historical views upgraded successfully.

## 3. Integration

- [x] 3.1 @regression (agent) run host and Windows-target lints, typecheck, blocking guard, formatting, docs and strict spec checks -> Local macOS. The host and Windows-target memory lints, package typecheck, blocking guard, format, public docs build, content and link checks, managed files and strict validation passed. All 11 final focused tests passed after adding a test-only limit to the fluctuating-count fixture. The original synchronous recovery allowance for blocked Windows file removal remains in place. Native Linux and Windows execution and combined coverage remain CI work. No live account was used.

# Verification

## 1. Target authority [critical]

- [x] 1.1 @e2e (agent) Resume through the CLI from a checkout with different configuration and instructions -> A macOS subprocess resumed by ID from a sibling checkout. Stderr named the target, stdout retained its JSON response, and a loopback Responses fixture observed the target instructions only. The source route had no usable key. Only the target file changed.
- [x] 1.2 @integration (agent) Refuse unapproved or substituted target authority and changed catalog evidence -> The initial headless attempt with --trust-workspace-once exited 3 before any provider contact or file effect. During separate PTY trust prompts a changed Git link and a competing driver advancing the selected session each prevented the switch. Source shell authority survived.

## 2. Terminal continuity [critical]

- [x] 2.1 @e2e (agent) Exercise a denied or busy switch and a successful switch in a native terminal -> The macOS PTY denied a switch, returned to the original composer, then selected the destination through the session picker. The next shell wrote a different marker at the same relative path and the terminal restored its original attributes on exit. A separate draft test kept multiline paste chips and withdrew pending commands without dispatch.

## 3. Compatibility

- [x] 3.1 @regression (agent) Run focused lifecycle, account, trust, static, docs and spec checks -> 24 focused tests passed on macOS, including the CLI, trust, account destinations, PTYs, lifecycle and owner recovery. Host and Windows-target lint and host type checks passed for the runtime and terminal. Formatting, the documentation build and link checks, repository metadata, strict validation and managed drift checks passed. Native Windows and Linux execution and coverage belong to CI. No live provider was contacted.

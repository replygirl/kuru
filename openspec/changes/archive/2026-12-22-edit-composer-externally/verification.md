# Verification

## 1. Private reversible import [critical]

- [x] 1.1 @unit (agent) exercise draft ownership, undo, successful multiline import and invalid saves -> Four macOS editor tests passed. Only a direct idle press was eligible. Undo brought back the original selection and paste projection after a multiline save. Missing, unchanged and oversized saves left them intact.
- [x] 1.2 @integration (agent) exercise private staging and checked file import with native filesystem fixtures -> Native macOS filesystem fixtures read the full draft through an owner-private handle. They accepted a checked rename and replacement at the exact limit and rejected invalid UTF-8, an escape, a missing file and one extra byte. No staging entries or backup siblings remained.

## 2. Terminal handoff [critical]

- [x] 2.1 @e2e (agent) use the real CLI under a PTY with a fixture editor and both variables -> The real macOS CLI handed its foreground PTY to VISUAL with a quoted argument and literal expanded Unicode paste. On return its resized frame contained the edited CRLF lines, with mouse capture still released, no leaked input, and no provider requests.
- [x] 2.2 @e2e (agent) drive default selection, failure and interrupt through native editor fixtures -> Both macOS PTY fixtures passed. With no variables the PATH fixture named nano edited the draft. A missing EDITOR, exit 44 and Ctrl+C kept the original. Subsequent input and terminal restoration succeeded and no draft directory remained. Repainting on return avoids a competing cursor query, and distinct per-launch markers prevent mistaking restored screen contents for editor readiness.
- [x] 2.3 @integration (agent) provide native Windows ConPTY acceptance and run Windows target lint -> The native ConPTY fixture covers a quoted VISUAL, failing launch outcome, interrupt, CRLF save and a private executable named notepad.exe. Platform and application Windows-target lint passed on macOS. Native Windows and Linux execution remain CI-only because this host is macOS.

## 3. Discoverability and checks

- [x] 3.1 @regression (agent) run scoped lint, formatting, docs and validation -> All seven focused unit tests passed, including the late directory replacement refusal, CRLF movement and help catalog. Both PTY tests passed twice after marker synchronization. Host and Windows target lint for the app and platform, format check, public docs build, link and content checks and initial strict validation passed. Workspace coverage remains with CI.

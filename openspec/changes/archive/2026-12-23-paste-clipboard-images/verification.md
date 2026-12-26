# Verification

## 1. Native clipboard capture [critical]

- [x] 1.1 @integration (agent) Read known bytes on a named macOS board and test a missing selection and a smaller transfer bound -> The dedicated private_desktop_image binary passed on macOS with a unique empty pasteboard, byte-for-byte PNG transfer and a one-byte cap refusal.
- [x] 1.2 @integration (agent) Check Linux virtual display and Windows private station fixtures and CI wiring -> macOS host and x86_64 Windows and Linux cross-target Clippy passed. The Linux harness uses a fresh Xvfb server and private selection. The Windows fixture creates a new station and desktop. Repository validation and workflow lint passed with scoped Xvfb prerequisites. Native Linux and Windows executions await CI.

## 2. Image review and submission [critical]

- [x] 2.1 @integration (agent) Prepare public image formats and a platform bitmap, a large image and malformed or excessive input -> All seven image codec tests passed, including native TIFF scaling from 4096 × 4 to 2048 × 2, refusal as a file, animation and byte budgets, malformed selections, orientation and draft limits. Native Windows DIB behavior awaits CI.
- [x] 2.2 @e2e (agent) Drive the attachment panel in a real terminal with a private image source -> All four focused macOS terminal and headless cases passed against isolated memory and controlled providers. The synthetic clipboard PTY proved unavailable fallback, draft preservation, deletion, scaling and receipt of exactly the selected normalized pixels with a safe public placeholder. I inspected the 80 × 24 attachment frame. The separate panel test also passed for ordinary text paste and F2 scope.

## 3. Compatibility

- [x] 3.1 @regression (agent) Check unchanged file selection and ordinary text handling, run focused lint, repository and documentation checks, and validate the change -> File and clipboard PTYs passed on macOS, including exact retry and removal. Rust and TOML formatting, host and Windows-target Clippy on app, connectors and platform, Linux-target platform Clippy, repository checks, workflow lint, docs build and links, and the strict apply gate passed. Native Linux and Windows runs, workspace coverage and any live subscription test remain separate. No personal clipboard or live account was used.

## Integration checks on 2026-12-26

The desktop bitmap check and the PowerShell command-order fixtures passed on macOS. Native Windows clipboard and Linux desktop behavior belong to the hosted platform checks and were not run on this host.

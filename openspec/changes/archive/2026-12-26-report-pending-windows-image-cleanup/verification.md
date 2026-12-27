# Verification

## 1. Truthful Windows cleanup traces [critical]

- [x] 1.1 @regression (agent) Exercise the exact pending phase through the portable stderr parser before and after its allowlist update -> The new case failed on macOS with `unknown helper trace phase` before the allowlist update. All four `update_trace` cases then passed, including rejection of a suffixed lookalike and malformed records.
- [~] 1.2 @integration (agent) Run the native large-local helper fixture with and without a held displaced file -> defer: macOS cannot execute Windows PE files and stock PowerShell. Native CI must observe `old_image_cleanup_pending` with both original identities retained through the checks before recovery and `complete` without a receipt for the unblocked case.

Package formatting and diff whitespace passed. Clippy passed for the host
`update_trace` fixture and for `update_trace` and `windows_update` targeting
`x86_64-pc-windows-msvc`. The host launch-budget derivation test passed.
Windows ARM64 job `160920317802` predates this change. Its trace does not
identify the original reason for a retained receipt.

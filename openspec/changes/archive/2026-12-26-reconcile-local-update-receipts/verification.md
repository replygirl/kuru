# Verification

## 1. Local updates on Windows [critical]

- [x] 1.1 @regression (agent) Check the local cleanup and previous updater's acceptance of a receipt after a bounded replacement -> An isolated macOS diagnostic exercised the Rust cleanup and receipt routines with the v0.12.0 helper verification code. With 134,217,729 local bytes on the original path it failed with `update image exceeds bounds or is empty`. After the fix the same test passed. The oversized receipt was gone, the 1,024-byte case retained its valid receipt, and both cases preserved the replacement and helper while removing old and backup files. This temporary source-level diagnostic used private non-executable data and was removed. The added native PE tests require Windows.
- [~] 1.2 @integration (agent) Replace a large local PE with a bounded fixture, both with and without a held file blocking cleanup, then use stock PowerShell recovery for pending cleanup -> defer: The macOS host cannot run the Windows helper or PowerShell 5.1. The new `windows_update` case compiled under Clippy on both Windows targets. It requires the normal path to retire the completed receipt and the blocked path to retain the displaced and rollback identities until recovery.
- [~] 1.3 @regression (agent) Present the bootstrap with oversized replacement or local metadata and recover a genuinely missing installed file -> defer: The `bootstrap_windows` fixture requires native Windows CI. Both Windows target lint checks compiled the fixture. It checks rejection of 128 MiB plus one replacement byte and 256 MiB plus one rollback byte before restoring the original local image and proceeding with a fresh installation.

## 2. Delivery checks

- [x] 2.1 @runtime (agent) Check Windows helper and fixture targets, host handoff and installer guidance -> Cross-target Clippy with warnings denied passed on x86_64-pc-windows-msvc and aarch64-pc-windows-msvc for all delivery targets and features. Three host handoff cases and four PowerShell diagnostic and launch budget tests passed on macOS. Docs build, link and content validation, code formatting, shell lint and managed-file checks passed. Native Windows execution remains with CI.

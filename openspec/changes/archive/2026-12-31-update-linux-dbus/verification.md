# Verification

## 1. Linux dependency resolution [critical]

- [x] 1.1 @regression (agent) Run the mandatory scan before and after updating the Linux client using one advisory revision -> At RustSec revision `1b4cf146bd6414dab203c41c203a025b7bf3ed59`, the package audit scanned 632 dependencies against 1,722 advisories. The original scan exited 1 for RUSTSEC-2026-0752 on zbus 6.11.0. The same scan with the patched lock exited 0 with no exceptions.
- [x] 1.2 @integration (agent) Inspect Linux x64 and Arm64 lock resolution, published checksums and the lockfile diff -> Both GNU Linux target trees report one zbus 6.12.0 for the platform, secret-service 6.0.0 and its keyring adapter. The three changed checksums match non-yanked crates.io releases for zbus, zbus_macros and zbus_utils. The os_pipe lock entry stays unchanged.

## 2. Repository quality

- [x] 2.1 @integration (agent) Run platform tests, formatting and lint on the host -> The macOS Arm64 platform tests passed (193 tests) along with platform lint and repository format checks. CI exercises Linux directly.

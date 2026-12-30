# Verification

## 1. Patched Linux credential transport [critical]

- [x] 1.1 @regression (agent) scan the old and new Cargo lockfiles against the same isolated RustSec database -> The delivery audit task against RustSec revision `55fbfd28e673c42dbf029e5ad0271f8b8c68d22f` exited 1 for `zbus` 6.9.0 and exited 0 for 6.11.0. Both runs loaded 1,711 advisories. The original lock had 631 packages, the updated lock has 632 and no exception was added.
- [x] 1.2 @integration (agent) inspect the locked Linux x64 and Arm64 dependency trees and compare all changed package checksums with the sparse index -> Both GNU Linux trees resolved a single `zbus` 6.11.0 under `kuru-platform`, `secret-service` 6.0.0 and `zbus-secret-service-keyring-store` 2.0.0. The five new crate checksums matched crates.io. Four versions moved up and `zruntime` 0.3.1 joined the 0.2.5 still required by `secret-service`. All `windows-sys` and `os_pipe` package records match the base lock.

## 2. Compatibility

- [x] 2.1 @integration (agent) run the host platform package tests and lint plus repository formatting and tooling checks -> All 193 host platform tests passed on macOS Arm64 with all features. Platform lint and typecheck, formatting, tooling lint and docs checks passed. Both Linux targets passed locked all-target checks and Clippy with clipboard, linux-shell and test-support. Local Linux cross-checks including optional audio could not compile maudio-sys without Linux C compilers. Native Linux execution and all-feature checks, including the isolated Secret Service fixture, run in CI.

# Tasks

## 1. Native regression fixtures

- [x] 1.1 Canonicalize both projects in backup.rs and exercise the real newer-store restore test for both schemas.
- [x] 1.2 Encode Ctrl+F through the Windows terminal test host and verify the committed key records and the unchanged session controls scenario.
- [x] 1.3 Run focused checks, including Windows target lint, and record which evidence requires a native Windows runner.

## Observations

Main run 51217203190 failed on both Windows hosts before reaching the behavioral checks. The native macOS restore test passed for both newer schemas with canonical paths. Both changed packages passed Windows-target Clippy, and code formatting passed. The key host now derives the same native R and E records and maps F to VK 70, character 6 and left Control. A native Windows run is needed to verify the actual ConPTY exchange and verbatim paths before merge.

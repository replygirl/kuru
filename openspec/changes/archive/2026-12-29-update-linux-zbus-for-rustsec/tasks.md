# Tasks

## 1. Update the shared Linux D-Bus dependency

- [x] 1.1 Reproduce the failing advisory scan and confirm the affected Linux dependency paths with the locked Cargo tree.
- [x] 1.2 Update the exact zbus pin and required lockfile entries, compare registry checksums and both Linux graphs, and rerun the same advisory scan to demonstrate the fix.
- [x] 1.3 Update the dependency audit record and confirm compatibility with platform tests, lint, format and repository tooling checks.

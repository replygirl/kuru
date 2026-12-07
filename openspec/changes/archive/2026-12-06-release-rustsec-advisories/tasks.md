# Tasks

## 1. Update and verify affected Rust dependencies

- [x] 1.1 Resolve the affected direct and transitive dependencies to patched
  stable releases. The locked workspace resolves with Rust 1.99.0 and the
  release's RustSec database reports zero vulnerabilities.
- [x] 1.2 Verify the RustSec scan and run the affected package and repository checks.
  Zero findings at RustSec revision `7720381ba9643c278c87f0a39c94c5e129d1522d`.
  Archive and delivery suites, legacy SQLite WAL import, format and workflow
  tooling pass locally.
- [x] 1.3 Document the resolved pins and update the archive dependency inventory.
  The delivery contract confirms the inventory matches the lockfile. The exact PR
  head must pass native CI, including the Windows ARM engine pin check, before merge.

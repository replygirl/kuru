# Tasks

## 1. Refresh compatible dependencies

- [x] 1.1 Regenerate `Cargo.lock` with Cargo, compare the changed checksums with the crates.io index and verify a locked workspace check and the advisory scan.
- [x] 1.2 Regenerate `apps/kuru-docs/package-lock.json` with the app's pinned npm. Verify the registry integrity hashes, clean installation, site build and content checks.
- [x] 1.3 Check that Cargo and npm propose no further compatible updates on a dry run and that the manifests and mise locks are unchanged. The archive commit follows this one.

## Evidence

- Confirmed the new crates.io checksums and the two npm tarball URLs, SHA-512 integrity values and dependency fields. The first targeted Cargo update also changed the parser used by cssparser-macros. A full Cargo update restored its existing syn 3.0.15 selection. Compared both final locks to their originals and confirmed only the four intended versions and their dependency references changed.
- The locked workspace typecheck passed on macOS Arm64. The repository audit scanned 725 packages against 1,729 RustSec advisories at `4aa6f0f063d6bc82de71ffb96c2e6ac5477029e2` and passed.
- A clean npm install with lifecycle scripts off installed 194 packages. The dependency tree showed hast-util-to-html 9.1.0 using property-information 7.3.1. The documentation build, six example tests, site content, links and anchors passed.
- The Cargo and npm dry runs found zero further compatible updates. The six newer Rust dependencies outside upstream constraints are documented in `docs/dependencies.md`. Verified unchanged package manifests and mise locks.

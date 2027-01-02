# Verification

## 1. Locked maintainer tools [critical]

- [x] 1.1 @runtime (agent) Run the CI-pinned mise with locked tools on Apple Silicon -> mise 2027.1.0 selected Node 26.15.1 and npm 12.2.3. The cargo-llvm-cov 0.9.4 version and show-env checks ran. Cospec 1.0.2 reported embedded OpenSpec 1.17.0 in range, doctor reported no errors or warnings and the managed check found no drift.
- [x] 1.2 @integration (agent) Compare release metadata and the five host records for each tool with downloadable platform assets -> 60 required records and 22 additional platform records matched upstream checksums. Communiqué 1.19.0 retained its provenance links. All 167 action uses across 14 repositories matched the commits resolved from the release tags.
- [x] 1.3 @integration (agent) Run the delivery, repository and workflow checks -> 549 delivery tests passed with four opt-in cases ignored. Host and Windows-target delivery Clippy, format:code, lint:tooling and hk configuration validation passed. The RustSec scan covered 684 dependencies at database revision `4aa6f0f063d6bc82de71ffb96c2e6ac5477029e2` and passed.

## 2. Documentation and launcher

- [x] 2.1 @runtime (agent) Install the docs lock from scratch and run docs:check -> the site built, content, links and anchors passed, and npm audit found zero vulnerabilities.
- [x] 2.2 @integration (agent) Run the delivery npm install test and publication fixture against loopback registries -> the matching package launched offline and all 13 publication tests passed.

The npm install case ran separately through test:npm. The remaining opt-in cases require a previous public binary and a prepared candidate, native Homebrew acceptance or an explicitly selected pnpm. Native Windows and Linux execution and combined 95% coverage belong to the full CI suite. No release or deployment ran locally.

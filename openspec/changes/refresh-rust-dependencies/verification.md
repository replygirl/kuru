# Verification

## 1. Locked workspace [critical]

- [ ] 1.1 @integration (agent) Compare the shared graph with crates.io and check the resolved lock and advisories -> current direct pins, compatible transitive graph and clean advisory check
- [ ] 1.2 @runtime (agent) Run the pinned compiler, native CLI and affected package behavior tests -> toolchain, completion, memory and connector behavior remain usable
- [ ] 1.3 @integration (agent) Run formatting, native and Windows-target lint and the repository checks -> the build remains reproducible across the configured targets

## 2. CI evidence

- [ ] 2.1 @runtime (agent) Check the Linux archive writer job on the proposed dependency graph -> two clean Windows Arm64 builds agree with each other and the committed archive digest

## Registry and target checks

Rust 1.101.0 reported commit `4fe83d837` and LLVM 23.1.8. Cargo reported
1.101.0. The sparse index matched all 92 exact pins and their checksums in
Cargo.lock. Fifty direct versions changed. A dry run of another full Cargo
update found zero compatible changes. The six newer versions excluded by
upstream requirements are described in the dependency audit.

The Linux x64 and Arm64 resolutions share zbus 6.12.0 for Secret Service.
Cargo's new unused-dependency diagnostic exposed a redundant macOS JSON
dependency in kuru-platform. Its direct edge now follows the Linux shell and
Windows process fixture. Locked, all-feature trees retained serde_json on
both architectures of Linux and Windows and omitted the direct macOS edge.

The delivery `bundle_build` test target passed all five checks, including
the exact archive writer input set and cache key mutation tests.

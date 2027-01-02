# Verification

## 1. Locked workspace [critical]

- [x] 1.1 @integration (agent) Compare the shared graph with crates.io and check the resolved lock and advisories -> all 92 direct pins matched the stable index. Cargo reported zero compatible updates. The repository audit passed with cargo-audit 0.23.0 against 1,729 RustSec advisories at `4aa6f0f063d6bc82de71ffb96c2e6ac5477029e2`.
- [x] 1.2 @runtime (agent) Run the pinned compiler, native CLI and affected package behavior tests -> all nine Rust packages were exercised on macOS Arm64 with the pinned toolchain. The memory package passed 1,047 tests, the runtime 681 and the connectors 793. All 245 enabled terminal and 147 CLI cases passed. The scope guard passed after the fixture correction described below.
- [x] 1.3 @integration (agent) Run formatting, native and Windows-target lint and the repository checks -> formatting, type checking, all nine native package lints, Windows x64 lint, tooling and managed-file checks passed on macOS Arm64. The final memory and terminal edits passed both native and Windows lint again. All seven lockfiles stayed unchanged.

## 2. CI evidence

- [x] 2.1 @runtime (agent) Check the Linux archive writer job on the proposed dependency graph -> [Bundle build](https://github.com/replygirl/kuru/actions/runs/53261945748/job/164942760852) produced two byte-identical ZIPs with SHA-256 `6efa8e9900d0f2a6e67159c1b52a1064e93a0677f1d2bbc97070aae51407a1ad`. Independent local hashing matched the pin and the offline importer accepted the archive. The first run establishes the pin. The PR action checks it again on the final head.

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

## Model assets

The public Hugging Face file metadata on 2027-01-02 confirmed the pinned
revisions, byte counts and SHA-256 digests for each selected input.

| Asset | Revision | Bytes |
| --- | --- | ---: |
| Pomni whisper-tiny.en ggml q5_0 | `e48392c8bf4f2051e6761a4334fce6b0661b7a3d` | 29,889,227 |
| HuKoTuH auto-mode-reviewer 0.6b Q5_K_M | `acb9d16e5d3ab06148319b915733efd2281f3929` | 444,420,864 |
| Qwen3-0.6B tokenizer | `c1899de289a04d12100db370d81485cdf75e47ca` | 11,422,654 |

The private mirror verified the speech input offline. The two permission
review inputs passed local checksum verification and the CPU evaluation.

## Compatibility checks

The pinned Rust 1.101.0 toolchain is the build default. On macOS Arm64
the declared minimum compiler, Rust 1.98.0, also passed
`cargo check --workspace --all-features --all-targets --frozen` in a
separate target directory with the verified local mirror. This included a
repeat with the final Windows Arm64 pins.

The integrated docs task passed the toolchain, formatting, lint, examples,
build, local link and anchor checks. The optional npm launcher installed
from the loopback registry and launched offline. All 13 isolated npm
publication recovery tests passed.

The index recheck on January 2 matched all 92 direct Rust pins and the
Cargo audit tool. It matched every one of 167 action references against
14 release commits, along with the mise, compiler, docs, packaging and
bundled engine tool pins. The tool lockfile check covered 60 required
platform assets and 22 auxiliary entries.

## Application and upgrade results

The TUI package run passed 1,122 tests with 13 ignored. One guard failed
because two constants preceded the async test's cleanup scope. Moving them
inside that scope fixed the guard. Its exact rerun, formatting and host
and Windows-target Clippy passed. The original two-terminal race,
including the negative control, is recorded separately. The full memory
rerun passed all enabled cases, and a further 29 runtime callers passed
after the last binary-scan changes.

The installed npm case initially lacked its required input. With
`KURU_NPM_TEST_BINARY` set to the absolute path of this checkout's
debug build, the isolated local registry install and offline terminal
passed. The same build passed all ten embedded-runtime checks with
`KURU_EMBEDDED_TEST_BINARY` set. Direct and updated cold launches both
worked. Its SHA-256 stayed the same across both tasks, and the npm tool
lock stayed unchanged. The opt-in desktop keychain check was left to
native CI.

An extra standalone platform coverage check on macOS fell below 95%
on both the old and new graphs. The measurements and cache experiment
are in the Cargo layout record. The Windows standalone gate and the
combined workspace coverage runs remain separate CI checks. The
unoptimized application link also emitted the existing large
`__eh_frame` performance warning. The first pull request build packaged
the optimized Linux x64, Windows x64 and macOS Arm64 executables.

The initial pull request's tests found binary-key handling errors and
required the measured Windows Arm64 pins. The engine and binary-key
records include those failures and the local corrections. The proposed
merge is checked afresh after the final push. Native Windows, Linux,
coverage, keychain and previous-release acceptance results belong to CI.

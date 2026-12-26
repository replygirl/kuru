# Verification

## 1. Host and launch evidence [critical]

- [x] 1.1 @integration (agent) Exercise forced unavailable support on Windows -> Refusal kept its reason and left no file behind for either restricted profile, on both architectures. All three jobs passed `missing_native_capability_never_runs_the_command` and `a_process_that_cannot_join_the_owned_job_never_runs`.
- [~] 1.2 @integration (agent) Exercise the Windows x64 native fixture -> defer: requires an x64 host with the facility. Hosted x64 has no `processmodel.dll`, so enforcement is unproved there. The ordinary launch reached every control and its cancellation stopped the descendant. The stand-in exports passed.
- [x] 1.3 @integration (agent) Exercise the Windows Arm64 native fixture -> Both Windows 11 jobs reported 20 accesses beyond the requested boundary. In all four restricted profiles the shell and its descendant were refused private records, excluded writes, the pipe and the listener. Cancellation ended both. Protection is incomplete: existing hard links stayed readable, and workspace-write also reached aliases and new nested names.

## 2. Boundary containment

- [x] 2.1 @regression (agent) Check serialization and native argument and policy validation with controlled data -> The policy layout, path, version, explicit denial, lifecycle and duplicate-report parser checks passed on both architectures. No profile grants application authority.
- [x] 2.2 @integration (agent) Check package manifests and host and Windows builds, lint and formatting -> Ordinary platform builds keep their current launch path and dependencies.

## Hosted evidence

CI run 51750175817 dispatched the full workflow on this change's code, and its three `native-platform` jobs passed: x64 in 159981040439, Windows Arm64 in 159981040472 and Linux Arm64 in 159981040379. The x64 coverage gate measured 8,252 of 8,670 lines, or 95.18%.

Run 51751217367 repeated them on head 7cdbd0aa8 with the same coverage: x64 in 159984366843, Windows Arm64 in 159984366948 and Linux Arm64 in 159984366820. Later commits rebase this change and correct its records. They leave `packages/kuru-platform` identical to that head.

Earlier runs of the same workflow failed on defects that no pull request job had shown:

- The probe's own assertions sat behind discovery, so hosted x64 never ran them. Review estimated that the coverage gate would fail.
- The nested shell had no `PATHEXT`. PowerShell then opens an executable as a document, without waiting for it, so no descendant check ran on any host.
- The fixture required an unchanged `TEMP`, which a restricted launch never has.
- Terminating the owned Job left a restricted shell and its descendant running for the full 180 seconds of their sleep. The Job had never held them.

## Local evidence

- On macOS Arm64, `mise exec -- cargo clippy --locked -p kuru-platform --all-features --all-targets --target x86_64-pc-windows-msvc --target aarch64-pc-windows-msvc -- -D warnings` passed for both targets. No Windows API or PowerShell fixture ran during compilation.
- `mise exec -- cargo tree --locked --target TARGET -p kuru-platform --depth 1 --edges normal` and the corresponding `--edges normal,dev` showed flatbuffers 26.12.11 only as a development dependency on both Windows targets.
- `mise run //packages/kuru-platform:format:check`, `mise run format:toml`, `mise run cospec:managed:check` and `git diff --check` passed.
- Native evidence belongs to the existing Windows platform jobs. Capability discovery precedes child startup. On a supported host the positive control exercises the same files, endpoints and stock modules with a normal Job. A reasoned unavailable result or any observed additional access leaves enforcement unproved. Setup or launch failure after discovery fails the test. Neither one enables any product route.

- After adding the separate hard-link probes for Git and Kuru configuration, `mise exec -- cargo clippy --locked -p kuru-platform --all-features --all-targets --target x86_64-pc-windows-msvc --target aarch64-pc-windows-msvc --target aarch64-apple-darwin -- -D warnings` passed in 39.57 seconds. `git diff --check` passed again. The command checked all three targets without executing the Windows-only probes.

- Review identified that a prefix comparison could count `root-git-alias-allowed` as a second `root-git` result. An exact parser now separates the first actor and last status delimiters and rejects duplicate, missing and invalid observations. A direct extraction of the pure parser and its regression into `target/operation-report.rs` passed one host test through `mise exec -- rustc --edition 2024 --test`. The Windows runner still owns the complete test.
- Startup now discovers support before any child. The fixture retains its loaded system module, fails any later setup error and immediately reports each observed gap. The three-target Clippy command passed again in 3.98 seconds.

## Native results on 25 December 2026

- [Windows x64 job 160150752133](https://github.com/replygirl/kuru/actions/runs/51803133967/job/160150752133) ran Windows Server 2025 build 10.0.26100, image `windows-2025-vs2026` version 20261213.340.1. Capability discovery reported OS error 126 for the missing system `processmodel.dll`. No restricted command ran.
- [Windows Arm64 job 160104608974](https://github.com/replygirl/kuru/actions/runs/51781913988/job/160104608974) and [repeat job 160150752644](https://github.com/replygirl/kuru/actions/runs/51803133967/job/160150752644) ran Windows 11 build 10.0.26200, image `windows-11-vs2026-arm64` version 20261213.244.1. Stock PowerShell and its child loaded the standard modules. Direct reads and writes, denials for the explicit private and protected names, the named pipe and loopback checks, and cancellation and Job cleanup matched the fixture.
- Each Arm64 job logged the same **20 additional accesses**. With network off and on, both the interpreter and its descendant read the synthetic sign-in file through a hard link in both restrictive profiles. In workspace-write they could also open two hard links to the protected Git and Kuru settings for writing and create a new nested `.git/config`. That is four read-only observations and sixteen workspace-write observations. The ordinary control could reach all fixtures. The probe deliberately reports those extra accesses even when its control assertions pass.
- Neither host established the promised Windows boundary. The probe remains a test-only capability experiment and grants no command authority.

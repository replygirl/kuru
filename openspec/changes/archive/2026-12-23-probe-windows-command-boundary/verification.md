# Verification

## 1. Host and launch evidence [critical]

- [~] 1.1 @integration (agent) Exercise forced unavailable support on Windows -> defer: requires the Windows-native fixture. Refusal preserves its reason, does not execute controlled command text and leaves no unrestricted effect.
- [~] 1.2 @integration (agent) Exercise the Windows x64 native fixture -> defer: requires the Windows x64 runner. Record the detected host capabilities, PowerShell and descendant access, private file and endpoint outcomes and observed Job cleanup. Record missing capabilities explicitly.
- [~] 1.3 @integration (agent) Exercise the Windows Arm64 native fixture -> defer: requires the Windows Arm64 runner. Record the same outcomes independently on Arm64. A partial result never counts as enforcement.

## 2. Boundary containment

- [~] 2.1 @regression (agent) Check serialization and native argument and policy validation with controlled data -> defer: the native parser check is Windows-only. Version, paths, network mode and required attributes match the expected native contract. No profile grants application authority.
- [x] 2.2 @integration (agent) Check package manifests and host and Windows builds, lint and formatting -> Ordinary platform builds keep their current launch path and dependencies.

## Local evidence

- On macOS Arm64, `mise exec -- cargo clippy --locked -p kuru-platform --all-features --all-targets --target x86_64-pc-windows-msvc --target aarch64-pc-windows-msvc -- -D warnings` passed for both targets. No Windows API or PowerShell fixture ran during compilation.
- `mise exec -- cargo tree --locked --target TARGET -p kuru-platform --depth 1 --edges normal` and the corresponding `--edges normal,dev` showed flatbuffers 26.12.11 only as a development dependency on both Windows targets.
- `mise run //packages/kuru-platform:format:check`, `mise run format:toml`, `mise run cospec:managed:check` and `git diff --check` passed.
- Native evidence belongs to the existing Windows platform jobs. Capability discovery precedes child startup. On a supported host the positive control exercises the same files, endpoints and stock modules with a normal Job. A reasoned unavailable result or any observed additional access leaves enforcement unproved. Setup or launch failure after discovery fails the test. Neither one enables any product route.

- After adding the separate hard-link probes for Git and Kuru configuration, `mise exec -- cargo clippy --locked -p kuru-platform --all-features --all-targets --target x86_64-pc-windows-msvc --target aarch64-pc-windows-msvc --target aarch64-apple-darwin -- -D warnings` passed in 39.57 seconds. `git diff --check` passed again. The command checked all three targets without executing the Windows-only probes.

- Review identified that a prefix comparison could count `root-git-alias-allowed` as a second `root-git` result. An exact parser now separates the first actor and last status delimiters and rejects duplicate, missing and invalid observations. A direct extraction of the pure parser and its regression into `target/operation-report.rs` passed one host test through `mise exec -- rustc --edition 2024 --test`. The Windows runner still owns the complete test.
- Startup now discovers support before any child. The fixture retains its loaded system module, fails any later setup error and immediately reports each observed gap. The three-target Clippy command passed again in 3.98 seconds.

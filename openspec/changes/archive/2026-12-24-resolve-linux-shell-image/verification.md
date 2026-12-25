# Verification

## 1. Native shell proof [critical]

- [x] 1.1 @regression (agent) Run the original unprivileged Linux file fixture with multicall coreutils -> The unchanged cat and descendant assertions passed on the hosted Ubuntu runner in job 159345324885.
- [x] 1.2 @integration (agent) Query the real current image and try aliases, protected and foreign links -> Only the caller's own image resolved, on a native Arm64 Linux kernel. Review found that the foreign link control named `/proc/$/exe`, which exists nowhere and so could not fail. It now names the shell's process, and an unrestricted run first resolves every link that the policy must refuse.
- [x] 1.3 @integration (agent) Exercise a new thread and an ordinary descendant in the restricted process -> The thread was refused and the descendant ran, on hosted x86-64 and on native Arm64. The unrelated unrestricted application path is unchanged.
- [x] 1.4 @unit (agent) Check exact, malformed, inaccessible and overflowing response ranges -> Only one private writable anonymous interval contains each permitted response.

## 2. Repository checks

- [x] 2.1 @integration (agent) Run platform checks and both Linux target lints -> Ordinary platform behavior and the restriction proof compile with the same ownership and unsafe-code policy.

## Evidence

The unmodified x86_64 probe on run `51554015030`, job `159332846988` (uid 1001), produced only the readiness byte `R` instead of `Rordinaryguidedone`. The runner reported `Unable to read /proc/self/exe: Operation not permitted` in `/usr/bin/cat` under read-only, network-off policy. The companion run on PR 423 reproduced it.

On macOS Arm64, `mise exec -- cargo test --locked -p kuru-platform --no-default-features --lib -- --test-threads=1` passed 102 tests. The isolated parser test passed with `mise exec -- rustc --edition=2024 --test packages/kuru-platform/src/unix/linux_proof/buffer.rs -o target/bl-response-tests` and the resulting test executable. It covers both inclusive lower and exclusive upper boundaries, zero and wrapping lengths, two adjacent mappings, read-only, executable, shared, file-backed, unrecognized named and malformed regions.

The fixture defers nonfatal signals while a notification is being handled and permits ordinary process creation, including only the blocking vfork form for a shared address space. The marker test compares the same executable under ordinary and restricted launches. The restricted branch must reject thread creation even when a shell descendant can run another utility. Any public integration must first address programs that require threads. No native Linux execution or user-facing support is asserted by these host checks.

`mise exec -- cargo clippy --locked -p kuru-platform --all-features --all-targets --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu -- -D warnings` passed for the Linux implementation and fixtures. A second pass also succeeded after moving the write handle acquisition behind the memory range check. These are target lint results only.

`mise run //packages/kuru-platform:lint ::: //packages/kuru-platform:typecheck` passed on macOS Arm64 with locked inputs. `git diff --check` found no whitespace errors.

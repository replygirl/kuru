# Verification

## 1. Refusal and approval [critical]

- [x] 1.1 @regression (agent) Compare an unavailable setup's engine-owned reason with the exact one-use review -> A rejected foreground command carries its fixed refusal reason into the prompt. Scope changes, closed channels and repeated grants still authorize no attempt.
- [~] 1.2 @runtime (agent) Read both product tool descriptions and run both restrictive Windows profiles directly and through shell_start -> defer: both profiles, both network settings and normal Windows execution require Windows runners after this change is integrated. The earlier hosted PSEC probes exercised the OS boundary, without this product diagnostic.
- [x] 1.3 @e2e (agent) Drive the existing post-hook review and partial-write cancellation tests in a real terminal -> Arguments, safety labels, previous effects and a fresh one-use approval remain visible.
- [x] 1.4 @eval (agent) Inspect the words offered to the actor and the one-use exception -> No tool can infer an enforced Windows scope or self-authorize its replacement.

## 2. Native verification

- [x] 2.1 @integration (agent) Record the hosted platform probe results -> Separate unavailable and partial native enforcement from successful controls.
- [x] 2.2 @integration (agent) Check affected host and Windows builds, documentation and repository checks -> Platform code compiles and the explicit refusal is reflected in user guidance.

## Evidence

- On macOS Arm64 the existing jobs fixture failed with the added assertion before the fix. The label contained “command never started” but omitted the refusal cause. After the fix `mise exec -- cargo test --locked -p kuru-connectors --all-features --lib -- jobs::tests::shell_profile_refuses_before_start_and_binds_one_unrestricted_attempt --test-threads=1` passed. The fixture matches the actual static failure against the displayed label, confirms both refused calls have no effects and verifies a changed selection cannot reuse the one-command grant.
- In the same checkout, with the package-prepared supervisor snapshot, `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test --locked --all-features -p kuru --test terminal -- shell_profile_review_ managed_shell_profile_cannot_be_relaxed --test-threads=1` passed three real terminal cases. The review used post-hook arguments. Cancellation preserved the prior partial write. A managed selection could not be relaxed.
- Inspected the actor descriptions and interactive review. On Windows a restrictive selection is explicitly unavailable. The setup message comes only from the static refusal, and never from a subprocess. The unrestricted exception is a separate one-use human decision unavailable under a locked policy. A prior exit still carries the possible-effects warning.
- The [native probe verification](../2026-12-23-probe-windows-command-boundary/verification.md) records x64 job 160150752133 and Arm64 jobs 160104608974 and 160150752644 with runner versions and the exact failed access checks. These observations rule out claiming either restrictive Windows profile on the tested boundary.
- On this checkout with prepared Dolt and speech inputs, `cargo clippy --locked -p kuru-connectors -p kuru --all-targets --all-features -- -D warnings` and the corresponding `cargo check` both passed under mise. The Clippy command also passed with `--target x86_64-pc-windows-msvc` and the delivery package's stand-in C tools. This compiles the Windows assertions without executing them.
- `mise run lint:tooling ::: format:code ::: docs:check ::: cospec:managed:check` passed, including the repository guard, VitePress build, link and content checks, formatting and managed files.

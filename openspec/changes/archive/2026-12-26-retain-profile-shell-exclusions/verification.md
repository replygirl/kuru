# Verification

## 1. Profile isolation and cleanup [critical]

- [x] 1.1 @regression (agent) Exercise handoff for a nested selected profile -> the macOS host reproduced a missing exclusion of the original user's file with the leaf-only handoff. After binding the enclosing tree, attachment excluded the original, selected and sibling files and admitted an ordinary path.
- [x] 1.2 @integration (agent) Replace the selected leaf, base or existing prefix after capture -> the portable handoff tests rejected a replaced base with an unchanged leaf, a replaced leaf with an unchanged base and an original directory moved deeper along the same reserved path.
- [x] 1.3 @integration (agent) Exercise Unix worker completion and scratch cleanup -> macOS foreground and background workers blocked reads and writes to all three local profiles. A grandchild's scratch file existed before cancellation and its directory was gone on return from shutdown. Disposable links and the wake-order check passed.
- [~] 1.4 @e2e (agent) Exercise Linux restricted shell and descendants with named profiles and thread control -> defer: this macOS host cannot run Linux launchers. The Unix process group, CLI and terminal fixtures require native Linux CI. Earlier kernel-probe results do not cover this integration.

## 2. Integrated surfaces

- [x] 2.1 @integration (agent) Check supported target builds and command fixtures -> platform and connector Clippy passed for all targets and features on macOS. The CLI, SDK example and targeted fixture binaries passed host type checks. Both Linux platform targets compiled under production and fixture configurations.
- [x] 2.2 @manual (agent) Check host documentation, SDK child dispatch and local selection -> the example calls dispatch_child before creating a runtime and pins the default local profile. The SDK page documents both dispatch options, explicit selection and remembered selection. Documentation and link checks passed.
- [~] 2.3 @e2e (agent) Invoke the application outside the system path with test support -> defer: the Linux-only CLI test requires native execution. It checks that an unconfined command reaches the application (exit 125 on an intentionally incomplete child invocation) and the kernel denies execution under each restrictive profile (shell status 126).

## Local evidence

On macOS Arm64, with one Cargo job and one test thread, all commands below ran through the repository's pinned mise environment. Tests used private temporary directories and synthetic file contents.

- `mise exec -- cargo test --locked -p kuru-platform --lib --features linux-shell -- handoff::tests::named_profile` reproduced the missing exclusion on the original leaf-only logic. The same test then passed with the corrected handoff.
- `mise exec -- cargo test --locked -p kuru-platform --features linux-shell,test-support --lib --test macos_confinement -- handoff::tests:: exclusion::tests:: names_are_literal route_selection_and_process_group_changes restricted_stock_commands inherited_policy_blocks` passed eight directory and handoff cases plus all four macOS launch cases. The handoff test checks both the lexical filter used on Linux and the reopened live exclusion.
- `mise exec -- cargo test -p kuru-connectors --locked --features test-support --lib -- jobs::tests::profiles:: shell_grants_bind_launch_settings shell_profile_refuses_before_start confirmed_completion_removes_only` passed 12 checks, including native path spelling, scratch removal, alias handling, cancellation, setup refusal, host settings and grant invalidation. Five targeted worker probes including pre-launch panic, EOF and lease release also passed.
- On both Linux targets, `mise exec -- cargo clippy --locked -p kuru-platform --features linux-shell --lib --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu -- -D warnings` passed. The same targets passed with `--features linux-shell,test-support --all-targets`, including the process fixture, thread and network controls and replaced-directory checks. These are compilation checks only. The fixture and normal dispatchers select their executable policy in code, independent of the environment and command arguments.
- `mise exec -- cargo clippy --locked -p kuru-connectors -p kuru-platform --all-features --all-targets -- -D warnings` passed on macOS.
- `mise exec -- cargo check --locked -p kuru --all-features --bin kuru --bin kuru-sdk-host --test cli --test terminal --test embedded_runtime` passed using existing verified local engine and speech inputs. These application checks were compile-only to keep the isolated build within its disk budget. No additional installed application, terminal, provider or credential runs were performed.
- `mise run docs:check` built the site, checked formatting and lint and validated local links and content.
- `mise run format:code ::: lint:tooling ::: cospec:managed:check` passed, including repository invariants and the managed file check.

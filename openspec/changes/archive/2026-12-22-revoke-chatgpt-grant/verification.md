# Verification

## 1. Revocation and local sign-out [critical]

- [x] 1.1 @integration (agent) exercise loopback OAuth with isolated credential stores -> macOS connector suite passed 345 tests with one live test ignored. HTTP fixtures observed a single POST with the rotated token, no replay or redirect, separate interrupted, refused and incomplete outcomes, and durable local sign-out even after caller cancellation.
- [x] 1.2 @e2e (agent) invoke the binary without a grant under malformed workspace configuration -> `malformed_configuration_diagnostics_do_not_echo_values_or_controls` passed against the CLI with an empty store. `signed_out_locally_distinguishes_the_four_remote_results` passed for all four messages.
- [~] 1.3 @runtime (human) run the opt-in check with a fresh isolated Kuru login -> defer: the maintainer scheduled the isolated live grant check for final acceptance after implementation. No browser grant was created. The isolated OAuth fixtures passed. CI run 51149068972 succeeded with 62 passing and four skipped jobs. Issuer behavior remains unverified live.

## 2. Documentation and regression

- [x] 2.1 @integration (agent) check the documentation site and command reference -> `mise run docs:check` built the public guide and verified local links, anchors and contents including the sign-out section.
- [x] 2.2 @regression (agent) check format, lint, type checking and managed specifications -> `mise run format:check`, connector type checking, native and Windows-target Clippy for connectors and CLI, and `mise run cospec:managed:check` passed on macOS.

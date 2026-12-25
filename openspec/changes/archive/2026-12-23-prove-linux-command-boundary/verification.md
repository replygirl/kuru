## 1. Native policy [critical]

- [x] 1.1 @integration (agent) Build the Linux package and fixture for each target -> Both supported Linux targets check with exact dependency pins.
- [x] 1.2 @integration (agent) Run the ordinary-user Linux x86-64 package fixture -> All four fixture tests passed on the hosted Ubuntu runner in job 159967519333, on head f5d8177bb. They cover paths, listeners, setup failure and cleanup.
- [x] 1.3 @integration (agent) Run the same fixture on Linux Arm64 -> All four fixture tests passed on the hosted `ubuntu-24.04-arm` runner in job 159984366820, on head 7cdbd0aa8 of the Windows probe stacked on this change. The whole platform suite also passed for an ordinary user in a local Arm64 Debian container. No native application support claim is made.
- [x] 1.4 @regression (agent) Check the host and Windows builds and repository gates -> Both package lint tasks passed with warnings denied. The new feature remains absent from ordinary builds. The cache inventory and negative mutation fixtures passed.

## Continuing coverage

The hosted Ubuntu partitions run this package only on x86-64. The `native-platform` job in `ci.yml` therefore gains an `ubuntu-24.04-arm` leg that runs `//packages/kuru-platform:test:launch-proof`, the suite holding this fixture. It does not run the whole package, because one unrelated test needs the Ubuntu keyring setup, which is written for the x86-64 archive. The workflow contract test pins the leg and its command.

## Observed locally

- On macOS Arm64, `mise exec -- cargo clippy --locked -p kuru-platform --all-features --all-targets --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu -- -D warnings` passed. The first pass caught an import that was only used on x86-64. Both architectures now compile with warnings denied.
- `mise exec -- cargo tree -p kuru-platform --locked --target x86_64-unknown-linux-gnu --edges normal` with `--features test-support` contains neither landlock nor seccompy. Selecting `--features linux-proof` includes landlock 0.4.8 and seccompy 0.1.1. `mise run //packages/kuru-platform:format:check` passed.
- This host cannot run the Linux fixtures. Compilation checks neither the ordinary user's notification rights nor actual file, listener and process outcomes. The native results are items 1.2 and 1.3 above. The proof is test-only.

### Other hosts and repository checks

- `mise run //packages/kuru-platform:lint` and `mise run //packages/kuru-platform:lint:windows` passed with all features and all targets. No Windows or Linux execution is inferred from these checks.
- `mise exec -- cargo test --locked -p kuru-delivery --all-features --test bundle_build -- engine_input_cache_key_covers_exactly_the_build_inputs an_unkeyed_build_input_or_a_non_input_in_the_key_is_rejected --test-threads=1` passed both cases. The release inventory contains exactly the two additional crate names required by the changed shared dependency graph.
- `mise run format:toml`, `mise run lint:workflows`, `mise run cospec:managed:check`, strict validation and `git diff --check` passed. The application command, installed packages and release workflow were unchanged. The CI section of `docs/development.md` describes the added Arm64 leg.

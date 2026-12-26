# Verification

## 1. Native package identity [critical]

- [x] 1.1 @integration (agent) Assemble from a checked five-target fixture and inspect all tar entries -> The stable wrapper references exact optional aliases. Every platform package contains that target's exact executable bytes. The archive inventory is deterministic and script-free.
- [x] 1.2 @regression (agent) Change an archive or checksum entry and attempt an overwrite -> Assembly rejects inconsistent inputs and preserves existing destinations.
- [x] 1.3 @integration (agent) Install through an isolated registry with npm and a second client -> Only the matching carrier tarball and the stable wrapper are fetched. The stable version takes precedence over platform prereleases.

## 2. Launch behavior [critical]

- [x] 2.1 @integration (agent) Run a local alias install with literal arguments and captured stdin, stdout, stderr, status and signal -> The executable sees exact input and the wrapper preserves output and exit behavior without registry access.
- [x] 2.2 @regression (agent) Remove or substitute the optional dependency and select an unsupported platform -> The launcher stops with guidance and performs no download or unrelated execution.
- [~] 2.3 @e2e (agent) Exercise the packaged install with native CI on each supported OS -> defer: The native jobs in verify-native-npm-installs require each OS and the exact staged candidate. Local registry coverage used synthetic carrier bytes.

## 3. Ownership [critical]

- [x] 3.1 @integration (agent) Attempt native source and release updates from the npm layout -> The resolved owner refuses both with npm's upgrade command before build, request, staging or replacement.
- [x] 3.2 @regression (agent) Supply near-miss layouts and existing managers, then check newer-release notices -> Unrelated installs keep their own behavior. npm-owned installs receive the literal npm hint.

## Local checks

- On Apple silicon macOS, `mise exec -- node --check packages/kuru-delivery/support/npm/kuru.cjs` passed. A local Node 26.10.0 synthetic layout under the worktree target passed empty and literal shell arguments, Unicode, stdin, stdout, stderr, exit 19, SIGTERM, a missing carrier and a substituted target. This proves launcher behavior only.
- The delivery `mise lock --platform linux-x64,linux-arm64,macos-arm64,windows-x64,windows-arm64` refresh added exactly the existing five-platform Node 26.10.0 entries and npm 12.2.0 entry from the docs toolchain. The command warned that a TUF trust root was unavailable for some unrelated GitHub attestations. Remaining verification passed. No prior lock entry changed.
- `mise run format:rust`, `mise run format:toml`, `mise run lint:workflows`, `mise run cospec:managed:check`, strict validation and `git diff --check` passed.

## Local evidence

- The two `--test npm` archive cases passed under `mise exec -- cargo test --locked -p kuru-delivery --all-features` in the 24-case filtered delivery run. The manager, alias, advisory and refusal checks in that run also passed.
- On macOS Arm64, npm 12.2.0 with Node 26.10.0 and the optional second client pnpm 10.17.1 each installed the stable wrapper and exactly one carrier from a temporary loopback registry. The npm case also exercised all five OS and CPU selectors and a global prefix. The selected native executable was a synthetic shell program. Both clients' launches passed literal, empty and Unicode arguments, stdin, both output channels, exit 19 and SIGTERM with the registry stopped. Missing or replaced packages, an unrelated ancestor installation and an unsupported architecture were refused.
- The first task-only Node pin did not activate under strict mise locking. Repeating the test with the identical existing app pins established the client behavior independently. Delivery's explicit `mise -E npm` profile now selects both exact tools, with a format-1 lock regenerated from matching tool pins for all five hosts.

- `mise run //packages/kuru-delivery:lint ::: //packages/kuru-delivery:lint:windows ::: //packages/kuru-delivery:typecheck` passed on macOS Arm64, including Clippy for Windows x64, with locked inputs and one worker.
- `MISE_LOCKED=1 mise run //packages/kuru-delivery:setup:npm` and `MISE_LOCKED=1 mise run //packages/kuru-delivery:test:npm` passed under the new delivery profile. The complete loopback registry scenario passed again in 4.98 seconds.

- With locked inputs, `mise run format:rust ::: format:toml ::: lint:workflows ::: cospec:managed:check ::: //apps/kuru-docs:format:check`, `mise run lint:shell` and `mise run cospec:validate` passed. `git diff --check` was clean.
- `mise run //apps/kuru-docs:lint ::: //apps/kuru-docs:build` built 17 documentation pages. The same freshly built tooling binary used for command help passed both `mise exec -- target/debug/kuru-delivery docs --root apps/kuru-docs/.vitepress/dist` and `mise exec -- target/debug/kuru-delivery repo --root .`. Local links, anchors, public artifacts and repository metadata passed. No public page was deployed.

- `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test -p kuru --all-features --locked --test update manager_owned_update_refuses_release_source_and_alias_without_effects -- --test-threads=1` passed on macOS Arm64 in 5.44 seconds. The original manager and alias checks now include an npm carrier under a path with spaces. The native binary rejected both managed update routes before the harness observed a build, network request or changed installation. The Windows-specific regression uses a Unicode root, retained executable identity and an idle loopback listener. Execution on Windows still requires native CI.
- After moving the optional manager hint into the existing awaited blocking boundary, the 24 selected delivery cases passed again. They include manifest ownership, hints, deterministic packages, release order, candidate integrity, provenance and engine-input checks.

- Final static checks with `MISE_LOCKED=1 mise run //apps/kuru-tui:lint ::: //packages/kuru-delivery:lint ::: //apps/kuru-tui:typecheck ::: //packages/kuru-delivery:typecheck ::: //apps/kuru-tui:lint:windows ::: //packages/kuru-delivery:lint:windows` passed for both packages, including Windows-target Clippy and host all-target type checking, in 767.35 seconds. Native Windows execution remains with CI. `git diff --check` was clean.

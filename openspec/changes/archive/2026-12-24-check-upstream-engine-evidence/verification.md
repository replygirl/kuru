# Verification

## 1. Pin acceptance [critical]

- [x] 1.1 @integration (agent) Check a fixture manifest, real local archive bytes and controlled GitHub CLI responses -> All upstream entries identify exact targets and digests, including verified evidence and successful searches with no evidence. A built archive has no upstream claim.
- [x] 1.2 @regression (agent) Change the proposed file, release tag, source, archive metadata, verifier status, subjects, discovery response or number of verified reports -> Each inconsistency stops the check without an acceptance receipt.
- [x] 1.3 @regression (agent) Offer an unsupported signature or deny access to the evidence lookup -> The refresh fails explicitly without reporting a successful empty search.

## 2. Maintainer-only operation

- [x] 2.1 @integration (agent) Exercise the task’s command help and ordinary bundle preparation tests -> The explicit task accepts an archive directory. Offline preparation and the source-built archive contract remain independent.
- [~] 2.2 @manual (human) Check a proposed upstream pin update against its live release and signing instructions -> defer: A live pin change requires a proposed upstream engine update. This change preserves the selected version, existing pins and credentials.

## Local evidence

- Both `upstream::tests::` cases passed under `mise exec -- cargo test --locked -p kuru-delivery --all-features --lib` with filters in a 24-case targeted delivery run. The first fixture failed because the synthetic upstream and built archives had different licence pins. The revised fixture gives both builds the same LICENSES bytes. The production pin check remains unchanged.
- The verifier used a temporary archive directory and controlled GitHub reports. Missing evidence, non-matching repositories, rejected evidence, discovery failures, a changed file and altered candidate metadata were exercised separately. No live pin or registry was changed.

- `mise run //packages/kuru-delivery:lint ::: //packages/kuru-delivery:lint:windows ::: //packages/kuru-delivery:typecheck` passed on macOS Arm64, including Clippy for Windows x64, with locked inputs and one worker.

- `MISE_LOCKED=1 mise run //packages/kuru-memory:bundle:verify-upstream -- --help` passed and printed the required archive directory and default pinned manifest without making an evidence request.
- `mise exec -- target/debug/deps/kuru_delivery-4da1f7587a4ac0d0 bundle:: --test-threads=1` passed 25 cases in 13.95 seconds, using the same all-features test binary as the preceding fixture run. The module filter included all six preparation cases plus its synthetic build and transfer-recovery submodules. The loopback release cases used controlled archives. No engine release was changed.

- With locked inputs, `mise run format:rust ::: format:toml ::: lint:workflows ::: cospec:managed:check ::: //apps/kuru-docs:format:check`, `mise run lint:shell` and `mise run cospec:validate` passed. `git diff --check` was clean.
- `mise run //apps/kuru-docs:lint ::: //apps/kuru-docs:build` built 17 documentation pages. The same freshly built tooling binary used for command help passed both `mise exec -- target/debug/kuru-delivery docs --root apps/kuru-docs/.vitepress/dist` and `mise exec -- target/debug/kuru-delivery repo --root .`. Local links, anchors, public artifacts and repository metadata passed. No public page was deployed.

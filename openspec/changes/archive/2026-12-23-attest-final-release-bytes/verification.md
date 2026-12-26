# Verification

## 1. Exact signed inventory [critical]

- [x] 1.1 @integration (agent) Assemble a synthetic full candidate, construct evidence and pass both verified statement fixtures through the release checker -> Every final archive and the checksum manifest are subjects by name and measured digest. No checksum sidecar is included.
- [x] 1.2 @regression (agent) Change archive or manifest bytes, a source SHA, workflow identity, a subject or an engine field, then repeat an entry -> Verification refuses each malformed or mismatched candidate.
- [x] 1.3 @integration (agent) Exercise both engine formats, misleading headers, duplicated, truncated and substituted inputs, and reused build metadata -> Exactly one archive per target matches the pins. Excess work is refused. Cached input carries the actual build origin.

## 2. Signing and verification boundaries [critical]

- [x] 2.1 @integration (agent) Read the actual workflows and mutate their pins, dependency graph and permissions -> Only the dedicated signer can issue attestations. Removed checks, unpinned actions, weakened verifier arguments and ordering errors are detected.
- [x] 2.2 @integration (agent) Drive bundle-build origin creation and cache admission with synthetic inputs and fake run metadata -> Valid receipts survive reuse. Missing, malformed and mismatched origin evidence is rejected.

## 3. Hosted acceptance

- [~] 3.1 @manual (human) Verify a future authorized Release candidate against its source and published archive digests and check the default mise install path on the real signed downloads -> defer: The exact version, hosted signing identity and final attestations require an authorized Release run. Keep the SLSA level and the default mise attestation path unclaimed until then.

## Local evidence

- Executed the producer and verifier scripts from the bundle workflow in a temporary fixture with synthetic identities. A hit during run 502 attempt 1 preserved the original run 29 attempt 3. All eight malformed receipts were refused. No signing or hosted credentials were used.
- `mise run format:rust`, `mise run lint:workflows` and `mise run cospec:managed:check` passed. The workflow fixture remains distinct from a live signing or release observation.

- `mise exec -- cargo test --locked -p kuru-delivery --all-features --lib --test bundle_build --test release_provenance --test release_workflow -- provenance:: engine_input_cache_key_covers_exactly_the_build_inputs an_unkeyed_build_input_or_a_non_input_in_the_key_is_rejected signing_is_isolated engine_origin_is_written required_release_checks_precede_the_only_publication_job --test-threads=1` was included in a 24-case delivery pass. Three origin, statement and verifier tests, two cache inventory tests, two attestation workflow tests and release ordering passed on macOS Arm64.
- Both statement fixtures compare every signed digest. Real Git, gzip, ZIP, temporary executables and subprocess outcomes were used with synthetic release contents. No identity token was requested and no release was signed or published.

- `mise run //packages/kuru-delivery:lint ::: //packages/kuru-delivery:lint:windows ::: //packages/kuru-delivery:typecheck` passed on macOS Arm64, including Clippy for Windows x64, with locked inputs and one worker.

- GitHub CLI 2.88.1 verified its own [public fixture inputs](https://github.com/cli/cli/tree/v2.88.1/pkg/cmd/attestation/test/data) with an empty isolated home, no credentials and no artifact execution. `gh attestation verify github_provenance_demo-0.0.12-py3-none-any.whl --bundle github_provenance_demo-0.0.12-py3-none-any-bundle.jsonl --repo actions/attest-demo --signer-workflow actions/attest-demo/.github/workflows/build-python.yml --source-ref refs/heads/main --source-digest a6c23b9806c593664f68637c8f9d45dfcf98b2db --predicate-type https://slsa.dev/provenance/v1 --deny-self-hosted-runners --format=json` returned one verified object. The public sigstore-js 2.1.0 example passed independently with its required `--digest-alg sha512` after the default SHA-256 refused it. Both results have the expected `verificationResult.statement`, subject and predicate layout.
- These old public payloads use an older builder ID and build type. Kuru compares the current fields from the [pinned release action](https://github.com/actions/attest/tree/1e69f48acb82d1966a394da916b4c1698aa569d6) and its toolkit implementation. The older payloads are evidence for the CLI report shape only. They cannot authorize a Kuru release.

- The action's exact [lockfile](https://github.com/actions/attest/blob/1e69f48acb82d1966a394da916b4c1698aa569d6/package-lock.json) selects `@actions/attest` 3.2.0. The public tarball matched that SHA-512 integrity string. Reading `package/lib/provenance.js` without installing or executing it confirmed the current GitHub workflow build type, runner environment, dispatch dependency URI and commit, and workflow-qualified builder. No older builder ID is accepted as an alternative.

- With locked inputs, `mise run format:rust ::: format:toml ::: lint:workflows ::: cospec:managed:check ::: //apps/kuru-docs:format:check`, `mise run lint:shell` and `mise run cospec:validate` passed. `git diff --check` was clean.
- `mise run //apps/kuru-docs:lint ::: //apps/kuru-docs:build` built 17 documentation pages. The same freshly built tooling binary used for command help passed both `mise exec -- target/debug/kuru-delivery docs --root apps/kuru-docs/.vitepress/dist` and `mise exec -- target/debug/kuru-delivery repo --root .`. Local links, anchors, public artifacts and repository metadata passed. No public page was deployed.

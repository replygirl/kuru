# Verification

## 1. Native storage survives restart [critical]

- [x] 1.1 @e2e (agent) Sign in, rotate, reopen and sign out through an isolated native service and loopback provider -> The loopback issuer and macOS test service completed fresh sign-in, rotation, independent reopens and sign-out. Scans of every private CLI data file, stdout and stderr contained none of the test token markers.
- [x] 1.2 @integration (agent) Reopen legacy sign-ins after stopping early and late in the migration -> Fresh child processes stopped before the native write, before and halfway through marker publication, and immediately after it. The half-written nonsecret candidate stayed distinct from legacy credentials and did not prevent reopening. Status followed the authoritative side each time. An ordinary model listing reused the same session without rotation. The checked leftover was removed, and an unrelated file survived.

## 2. Locked or denied access [critical]

- [x] 2.1 @integration (agent) Refuse a locked, denied, unavailable or substituted native account -> Locked, denied, unavailable and absent-after-enrollment responses preserved the marker and request count through login, auth, model listing, doctor and logout. Copied markers and replacement files were rejected by the binding tests.
- [x] 2.2 @regression (agent) Inspect an existing private file without activation and select an API key independently -> Pure status, doctor and explicit API-key probes left the legacy bytes and issuer request count unchanged. The API-key route remained usable after subscription sign-out.

## 3. Credential ordering [critical]

- [x] 3.1 @integration (agent) Race independent refresh operations, logout and an older login -> Two processes presenting the old grant caused one refresh. The second rotation raced logout and the next process observed no session. Older browser and device activations remained fenced by the intervening logout.
- [x] 3.2 @regression (agent) Replay the existing connector cancellation and post-reply publication failure cases -> The canceled exchange, abandoned caller, lost publication reply, follow-up read failure, rollback, stale generation and interrupted sign-out cases passed with the existing checked intent and revision fences.

## 4. Account feedback [critical]

- [x] 4.1 @e2e (agent) Check CLI, doctor and interactive sign-in feedback on a host without a credential service -> The synthetic host without a credential service reported the private file on device login, CLI auth, human and JSON doctor, and real terminal status. The three preflight refusals created no sign-in directory or login traffic.
- [x] 4.2 @e2e (agent) Inspect the same surfaces on a host with a usable credential service -> The macOS test service produced native location feedback on login, CLI auth, doctor and the PTY. Interactive sign-out restored a usable composer and the test-only cleanup checked deletion of its signed-out generation.

## Observed on macOS ARM64

- Under the repository mise environment, the locked all-feature connector library run selected `auth::tests::`, `auth::store::`, `auth::login::` and `auth::http::`, excluding MCP OAuth. All 45 synthetic tests passed. The one live logout test was ignored because it requires the operator to sign in. No provider login or existing credential was used.
- With the package-owned memory supervisor prepared, `KURU_TEST_NATIVE_SUBSCRIPTION=1 mise exec -- cargo test -p kuru --locked --all-features --test terminal --lib -- accounts:: authentication:: doctor:: --test-threads=1` passed all 13 selected PTY and CLI cases and nine app library cases. The test-only Kuru service used real macOS Keychain and a private loopback issuer. It exercised separate processes, interruption before staging, interruption on each side of publication, concurrent rotation and controlled logout during refresh. The child removed only the checked signed-out test generation.
- The prerequisite platform checks at `9ae815f4b` covered the separate service and record framing, unrelated synthetic entries and generation-checked replacement. The connector vault exercised size limits, partial publication and recovery.
- A final affected app run passed 10 selected library cases, all 10 doctor and all four login CLI cases, and five affected terminal cases. A clean follow-up `KURU_TEST_NATIVE_SUBSCRIPTION=1 mise exec -- cargo test -p kuru --locked --all-features --test terminal -- accounts::storage:: --test-threads=1` passed all four storage fixtures including the mid-write interruption and the nonsecret fragment check.
- The connector and app passed their package-owned host and Windows-target lint and type checks. Production `cargo check --locked` passed via mise for the connector library and the app binary without test support. Repository checks, formatting, documentation build and link checks, and Cospec managed-file checks passed. The second lint, type, repository, formatting and managed pass included the partial-marker adjustment.
- The checks above ran before test builds selected the fixture service through a separate host. The connector suite, the connector lints for the host and Windows, and a production check of the app binary passed again afterwards. The real macOS service was not used again, so the fixture sign-in, rotation and restart checks above have not been repeated on the corrected code. The `native-platform` and app test jobs in CI run them.
- The marker first bound the directory's whole identity. A new test then failed because a changed Unix device number was refused, and passed once the marker left that number out. It still refuses another directory, and on Windows another volume.
- Native Linux and Windows execution remains for the existing CI runners. The terminal fixture requires the real test service when `GITHUB_ACTIONS=true`. Windows cross-target lint establishes compilation only. Local combined coverage was left to the shared CI gate. The live user-participation logout check remains deferred.

## Integration checks on 2026-12-26

The macOS PTY journey `a_locked_store_still_opens_the_terminal_and_allows_a_file_sign_out` now runs and passes with the synthetic issuer and locked store. It verifies the file location, an acknowledged sign-out and the resulting session. The no-login-traffic refusal case, 13 connector tests across the vault, binding and logout, and the platform directory identity test passed. A live keychain after replacing an executable was not tested. Native Windows and Linux execution remain for CI.

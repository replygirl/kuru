# Verification

## 1. Each credential service is isolated [critical]

- [x] 1.1 @integration (agent) Exercise a fresh test-service subscription credential through the actual native interface -> On macOS ARM64, the test-only item reopened correctly, stale deletion was refused, and deleting the expected generation left it absent.
- [x] 1.2 @regression (agent) Supply recognized unavailable, locked and denied native failures and transferred item envelopes -> Exact local classes were distinguishable, unknown text did not escape, and record substitution across Kuru services was refused.

## 2. One checked generation survives interruption [critical]

- [x] 2.1 @integration (agent) Exercise both connector families through the shared native item protocol using isolated backing items -> Maximum escaped input passed. Missing pieces and a moving manifest refused access without mutating the observational read.
- [x] 2.2 @regression (agent) Repeat the existing MCP logical codec, exact bounds and interrupted generation cases -> Historical addresses, serialized bytes and bounds matched. Each interrupted synthetic mutation recovered one complete generation.

## Scope

Account activation, existing-file migration, cross-process sign-in and status reporting follow once the independent storage substrate has been verified.

## Observed checks

- On macOS ARM64, `KURU_TEST_NATIVE_SUBSCRIPTION=1 mise exec -- cargo test --locked --all-features -p kuru-platform --lib -- secret::tests::subscription_records secret::macos::tests:: secret::tests::memory_and_mcp_use_distinct secret::tests::native_secret_errors` passed five cases. The only live keychain writes used an isolated synthetic account in io.kuru.fixture.chatgpt. A separately opened reader saw the same value, a stale generation could not delete it, exact deletion succeeded and a new read proved absence. The macOS interaction check also observed restoration of the pre-existing prompt setting.
- `mise exec -- cargo test -p kuru-connectors --locked --all-features --lib -- native_vault::tests:: mcp_credentials::tests::logical_codec auth::store::tests::` passed nine cases. The largest escaped token fields fit. A missing part, changed manifest, corrupt envelope, wrong family or inaccessible native facility could not return a credential. Each synthetic interruption resolved to one complete generation, preserving the earlier MCP bytes and addresses.
- Host and Windows-target lint plus type checks passed for platform, connectors and memory. The Linux noninteractive path passed `mise exec -- cargo clippy --locked -p kuru-platform --target x86_64-unknown-linux-gnu --all-features --all-targets -- -D warnings`. Platform checks were repeated after removing the potential D-Bus unlock race. No subscription path invokes a desktop prompt. Only the checked encrypted session carries the secret. The plain session creates a non-replacing reservation with public identity only.
- Repository validation, formatting, Cospec managed drift, public documentation build, links and content passed with the owning mise tasks. The only added dependency edges point at existing locked releases. Secret Service 5.2 and zbus 5.19 are the latest compatible 5.x releases shared with keyring's Linux adapter. Version 6 uses the next D-Bus major.
- Native Linux and Windows execution requires their CI hosts. No user credential store, real provider or account was used. The workspace coverage run is left to CI.
- The checks above ran while the platform's `test-support` feature replaced the production service name. The delivery package enables that feature in shipped builds, so a release would have stored real sign-ins under the fixture name. The production service now keeps its name in every build, and only a fixture constructor selects the fixture. The corrected assertion failed first, then passed with the platform suite and the host, Windows-target and Linux-target lints. The real macOS fixture item was not written again. Native CI exercises it.

## Integration checks on 2026-12-26

Native macOS filesystem identity, synthetic vault publication, aborted write, passive inspection and item-family checks passed. The fixture service-name test is Linux-only and awaits its native CI host. No user credential store was accessed.

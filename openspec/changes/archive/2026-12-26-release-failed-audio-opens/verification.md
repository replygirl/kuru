# Verification

## 1. Device initialization [critical]

- [x] 1.1 @regression (agent) Force maudio initialization to fail with capture and playback callbacks on the null backend -> the original strong capture keeps both allocations alive and the corrected callbacks release both buffers
- [x] 1.2 @integration (agent) Exercise real null capture, playback, cancellation and reopening -> capture finishes at the sample bound, playback drains and cancelled streams can reopen
- [x] 1.3 @runtime (agent) Verify permission and silence outcomes in the native adapter tests -> explicit refusal maps to a fixed error and delivered silent frames still count as progress

## 2. Build and documentation

- [x] 2.1 @integration (agent) Check optional audio code with host and Windows-target Clippy and host type checking -> checks pass with all features
- [x] 2.2 @integration (agent) Run format, documentation and managed workflow checks -> docs and static checks pass

## Evidence

On macOS arm64, `mise exec -- cargo test --locked -p kuru-platform --all-features --lib audio::tests::` ran against maudio 0.1.16. With the strong callback ownership extracted into the tested helpers, both initialization failures returned the expected native invalid-channel error and both buffer probes still upgraded (4 passed, 2 failed). With weak callbacks both probes expired and all 6 tests passed. The null device delivered exactly 641 silent samples, drained playback, reopened after cancellation and delivered 7 more. The error mapping and stall tests also passed.

Host `cargo clippy` with warnings denied and `cargo check` passed for the locked platform package with all features and targets under mise. Windows x64 MSVC Clippy passed using the repository's lint-only native tool shims. `mise run lint:tooling ::: format:code ::: docs:check ::: cospec:managed:check` passed.

No real device, OS permission change or live service was used. This checks explicit refusal and silence separately. It does not determine which behavior any particular hardware or privacy setting chooses. Cross-lint is compile evidence only. The dependency can retain its callback box following a failed initialization, but no recording or reserved PCM remains in that state.

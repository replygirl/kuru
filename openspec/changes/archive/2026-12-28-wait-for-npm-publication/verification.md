# Verification

## 1. Delayed registry evidence [critical]

- [x] 1.1 @regression (agent) run the pinned publisher against a loopback registry that withholds a successful upload for several simulated minutes -> The original code failed two of seven publisher tests, including `Cannot confirm 1.10.0-darwin-arm64. npm reported success.` With the fix `mise run //packages/kuru-delivery:test:npm:publish` passed all seven. The first write became visible after 180 simulated seconds, the next after three, and the subsequent rejected write stopped after 15.
- [x] 1.2 @integration (agent) exercise expiry, lost replies, conflicting inventory and client failure through the delivery test task -> The same run proved one write and a 600-second total wait on permanent lag. It stopped on conflicting bytes and a lost earlier carrier, recovered a dropped reply and published each of the six accepted versions exactly once in order.

## 2. Release operations

- [x] 2.1 @runtime (agent) compare the public npm records for the original release with the candidate -> [Release](https://github.com/replygirl/kuru/actions/runs/52439590025) stopped after successful macOS ARM64 and Linux ARM64 uploads on attempts 1 and 2. On 2026-12-29 the public registry revisions appeared at 05:24:47 and 05:33:33 UTC. Both downloaded tarballs matched the independent SHA-512 measurements from the verified release. The running workflow retains its original code.
- [x] 2.2 @integration (agent) run release contract and documentation checks -> Delivery `test:release-contracts` passed 76 checks. Its three opt-in checks cover native Homebrew and npm and optional pnpm. `test:npm` separately passed the isolated npm install. No client code changed, so this branch did not rerun Homebrew or pnpm. `mise run docs:check` passed the build, local links and anchors.

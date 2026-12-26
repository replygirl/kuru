# Verification

## 1. Package installation [critical]

- [x] 1.1 @equivalence (agent) Compare local target and full release assembly for the same candidate -> Launcher and carrier tarballs match byte for byte. Corrupted input never reaches launch.
- [x] 1.2 @integration (agent) Install selected packages from a temporary loopback registry with scripts disabled -> Only the expected two tarballs are fetched. The installed executable equals the selected target and the manager refuses self-update.

## 2. Native launch [critical]

- [x] 2.1 @e2e (agent) Run the installed launcher on an available host with the registry stopped -> A cold offline demo succeeds, a real terminal completes its input frame, and an invalid command exits nonzero with the original diagnostic.
- [~] 2.2 @runtime (agent) Run the native acceptance matrix on macOS Arm64 and Linux and Windows x64 and Arm64 -> defer: Native Linux and Windows x64 and Arm64 jobs are hosted checks. Only macOS Arm64 was exercised locally.

## 3. Publication gate [critical]

- [x] 3.1 @regression (agent) Remove or redirect any native npm acceptance input or task in workflow fixtures -> Contract tests reject the drift and retain all existing route checks.
- [~] 3.2 @runtime (agent) Run staged acceptance against an authorized assembled and signed release -> defer: No Release dispatch, signing or publication was authorized. This local run used checked fixtures and the selected macOS executable.

## Local evidence

On Apple silicon macOS, `mise exec -- cargo test -p kuru-delivery --all-features --locked --test npm` passed the release, local assembly and damaged-input cases. The pinned isolated client task passed (5.83 seconds). An unchanged locally built Kuru image from the npm launcher branch was selected through `target/debug/kuru-delivery install-local` under this worktree's temporary target directory. With `KURU_NPM_TEST_BINARY` pointing at that 128,103,536-byte snapshot, `MISE_LOCKED=1 mise run //packages/kuru-delivery:test:npm:native` passed one native macOS test (27.76 seconds after compilation). The loopback client fetched exactly the stable launcher and one native carrier. The installed executable matched byte for byte. With the registry stopped, the real launcher reported its version, preserved the native invalid-command status and diagnostic, refused update with the npm command even with an absent release directory, completed a cold offline demo and reached the completed composer frame on a real PTY. The quit check and normal terminal restoration passed, then the fixture released its data directory.

The synthetic workflow regression removes each npm step, gates it to one OS, changes its order, and changes every selected environment field. Each mutation was refused. The first direct Cargo invocation did not load the package's Cocogitto tool and four release tests failed. The owning `mise run //packages/kuru-delivery:test:release-contracts -- -- --test-threads=1` then passed all 73 active cases, including all 42 release workflow tests and four npm tests. Three separate client or native acceptance entrypoints were ignored by the ordinary suite. The pinned npm fixture and the native npm PTY were exercised explicitly above.

The application and delivery package `lint` and `lint:windows` tasks passed, including both terminal entrypoints. Windows-target checks are compile-time evidence only. The initial format check requested the normal module order for the new terminal helper, which was applied before rerunning.

Host type checks, `format:code`, `lint:tooling` (including workflow and repository checks) and `docs:check` passed. The final application graph took 364.42 seconds on this machine. Local documentation built with public links and anchors intact. No live install, publication or hosted job ran from this checkout.

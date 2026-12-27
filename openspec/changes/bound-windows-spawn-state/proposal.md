# Proposal

## Why

The Windows isolated-shell implementation added a retained creation future inside every ordinary Windows launch. The size propagates even to callers that only open a memory service. The unoptimized x64 Windows runtime job also exhausted its thread stack during the IFS reopen test. A future size measures stored state, not peak stack usage, so check both independently.

## What Changes

Pin the nested creation future in a box when polling an ordinary Windows launch. This costs one allocation per process launch and keeps setup for the pipes and process out of each enclosing future. Preserve the public process API, cancellation behavior, explicit handle list, suspended verification and ownership through confirmed cleanup. Leave the shell policy and the test stack size alone.

## Benchmarks

Compare the same call sites with the pinned Clippy large_futures lint on x86_64-pc-windows-msvc, locked kuru-runtime library and tests with all features. Sizes in bytes are the compiler's measurements, not elapsed times.

| Await site | Before isolation | With isolation | After optimization |
| --- | ---: | ---: | ---: |
| IFS reopen (builtins.rs:445) | 37000 | 37480 | 36888 |
| Memory parent attach (project/parents/personal.rs:153) | 20256 | 21792 | 19424 |
| Runtime personal preparation (personal.rs:329) | 41592 | 44664 | 39928 |

Run `cargo clippy --locked --target x86_64-pc-windows-msvc -p kuru-runtime --lib --tests --all-features --message-format=short -- -W clippy::large_futures` under mise with the repository's Windows lint configuration and prepared bundle. Compare the ordinary launcher with the retained variant and then with the boxed variant, keeping the original reopen fixtures throughout. The retained variant added 215 lint findings. After boxing, the same 171 sites as before isolation were reported. Of those, 67 required fewer bytes and 104 were unchanged.

## Impact

The Windows process implementation in kuru-platform and callers' compiled future sizes. No dependency, interface or behavior changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

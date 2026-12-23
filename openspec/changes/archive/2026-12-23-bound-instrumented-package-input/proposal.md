# Proposal

## Why

The macOS test-profile executable on main with coverage now exceeds the 192 MiB raw fixture guard before the offline installation test can prepare its private copy. The same selected test passed on both incoming changes with ordinary compilation. Removing debug symbols still leaves a large dynamic export table for private Rust implementation details in this standalone executable.

## What Changes

- Restrict the macOS debug executable's public linker symbols to its entry point. Verify that the real instrumented executable still writes profiles and works after an offline packaged install and update.
- Bound the private pre-strip snapshot and each read against the captured size. Allow one additional shipping budget for compiler data in the raw fixture. Preserve the independent post-strip shipping limits and identity checks.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

The TUI binary's macOS debug link, embedded-runtime acceptance fixture and contributor documentation change. Release builds, distribution format, extraction budgets, coverage map collection and test selection stay unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

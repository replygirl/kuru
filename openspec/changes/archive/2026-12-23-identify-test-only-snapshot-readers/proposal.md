# Proposal

## Why

Several RPC edits update a checked snapshot alongside the implementation. The snapshot has one Rust test module as its only reader, but its presence alone currently forces every memory test. Keep the complete reader module alongside the affected Rust tests when that relationship is visible in Git.

## What Changes

- In the pull request test selection scripts, recognize a modified text snapshot with one exact test module reader under the same source tree.
- Require existing Rust matches, include every declared test in the reader module and preserve full runs for additions, removals, multiple or unknown readers and all other non-Rust inputs.
- Add isolated Git fixtures and document the fallback in the contributor guide.

## Impact

Changes delivery test planning and invocation. Full main coverage, required checks and the native platform matrix stay unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior

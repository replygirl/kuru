# Proposal

## Why

A function passed to a Rust iterator or result adapter is a dependency even without an explicit call. Editing `hook_annotation` currently selects direct callers but skips the parallel post-hook case that passes it to `filter_map`.

## What Changes

- Teach `packages/kuru-delivery/support/pr-impact.awk` to follow function paths used as callbacks in the existing local and workspace caller graph.
- Exercise mixed changes, callback paths and unrelated locals in `packages/kuru-delivery/tests/repo_validation.rs`. Document the selection boundary.

## Impact

The same PR workers run tests reached through the extra references. No new jobs, required checks, tools, secrets, test names, broad suite triggers or changes to full main checks.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

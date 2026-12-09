# Proposal

## Why

The hosted-CI and Release-workflow paragraphs of `docs/verification.md` had drifted
from the workflows: they named an Intel macOS runner and four Windows coverage shards
that no workflow has, and omitted signing, notarization, Homebrew acceptance and
several required CI jobs. A note under the v0.3.2 record carried those facts instead.

## What Changes

- `docs/verification.md`: rewrite the hosted-CI paragraph and the Release-workflow
  paragraph from `ci.yml`, `native-tests.yml`, `quality.yml`, `bundle-build.yml` and
  `release.yml`, and trim the note under the v0.3.2 record to its historical caveat
  and the v0.12.0 Release run link. The dated evidence records are untouched.

## Impact

Contributors reading the CI graph and release candidate acceptance description.
No workflow, code, test, dependency, AGENTS.md or other documentation changes.

## Surfaces

- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [ ] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [ ] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape

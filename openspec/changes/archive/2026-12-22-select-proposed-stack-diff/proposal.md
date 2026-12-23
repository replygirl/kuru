# Proposal

## Why

GitHub Actions run 51198824680 rejected a valid stacked merge. Its first parent is GitHub's proposed merge of the preceding PRs, whose SHA differs from the event's branch tip.

## What Changes

- Compare the verified proposed merge to its actual first parent in `.github/workflows/pull-request.yml`. Require the expected head and propagate planning failures.
- Explain the two-parent check in `docs/development.md`.

## Impact

Only the existing pull request ci-gate changes. Its name, permissions, installation and test requirements stay fixed. No new secrets or changes to main CI.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior

# Proposal

## Why

The PR runner timed out fetching the native secret-store packages via the HTTP Azure mirror before any tests started in job 159095367512. Full CI and release checks already recover from this failure.

## What Changes

- Use the same signed Ubuntu archive, fetch bounds and one retry in `.github/workflows/pull-request.yml`.
- Compare the PR step with the existing native check in the delivery workflow tests and document the common behavior.

## Impact

Only Linux jobs that already install the credential-store fixture change. Keep the test selection, job timeout, secrets, release workflow and required checks unchanged. Keep the shell block in the workflow so the existing apt source validator can inspect both fetches.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior

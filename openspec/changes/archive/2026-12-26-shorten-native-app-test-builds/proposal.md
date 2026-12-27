# Proposal

## Why

Windows app workers repeatedly stopped at 60 minutes during terminal tests,
including [the gateway branch](https://github.com/replygirl/kuru/actions/runs/52020728407/job/160849622362)
and [a later documentation branch](https://github.com/replygirl/kuru/actions/runs/52041533342/job/160913016150).
[One worker](https://github.com/replygirl/kuru/actions/runs/52038706446/job/160903813849)
still had eight cases left. Applying Linux size optimization on other hosts
adds compilation work to the app tests.

## What Changes

- Use the fast runtime test profile in the app's macOS and Windows package tests
  and embedded installation checks in `apps/kuru-tui/mise.toml`.
- Allow for full Windows app runs in `.github/workflows/pull-request.yml`.
  Preserve the current limits on other PR workers.
- Explain the distinction in `docs/development.md`.

## Impact

No added workers or credentials. No changes to packaging limits, the release
profile, product deadlines, selected tests or the required CI gate.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior

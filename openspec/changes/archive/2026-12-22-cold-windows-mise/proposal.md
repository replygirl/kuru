# Proposal

## Why

Windows cold starts fail before installing the selected tools. Run 51159678596 verified the mise ZIP, then the pinned action required the absent unzip command.

## What Changes

- Pin the upstream action with native Windows extraction in `.github/workflows/{ci,native-tests,bundle-build,quality,release}.yml`.
- Retain the pinned mise binary and targeted tool lists.

## Impact

Setup on GitHub runners only. No changes to release triggers, secrets, permissions or required checks.

## Surfaces

- [ ] interactive
- [x] deploy — CI job setup
- [ ] integration
- [ ] agent-behavior

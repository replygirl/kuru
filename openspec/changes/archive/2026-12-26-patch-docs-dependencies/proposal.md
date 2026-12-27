# Proposal

## Why

GitHub reports twelve open alerts in the documentation app's npm lockfile.
It still resolves Vite 8.2.2, markdown-it 14.3.1 and minimatch 10.2.6.
The current LLMs text plug-in requests minimatch 10, which cannot reach
the patched 11.x releases through an ordinary lockfile refresh.

## What Changes

- Pin a compatible release of the documentation plug-in supporting minimatch 11.
- Refresh the affected Vite, markdown-it and minimatch trees through the
  docs app's pinned npm. Check package integrity and the generated site.

## Capabilities

### Modified Capabilities

## Impact

Only the documentation package and its lockfile. No changes to how the site is
served, how Kuru is installed or how releases are published.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

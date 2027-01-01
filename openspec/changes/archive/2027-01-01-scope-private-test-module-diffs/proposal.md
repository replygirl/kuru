# Keep private test edits out of the public caller walk

## Why

An edit inside a test-only module changed a private method called `name`. The workspace trace linked it to an unrelated public method and selected 515 runtime tests through another package.

## What Changes

- Keep ordinary local tracing in `pr-impact.sh` and `pr-impact.awk`. Exclude a changed source from the cross-package symbol walk only when a stable Rust module declaration confines it to tests.
- Preserve imports, whole-source checks and broad handling of shared, ambiguous or changed declarations. Cover both directions in the real Git planning fixture and document the boundary.

## Impact

Only the PR selector and its tests and documentation change. Keep existing full-package fallback, runner rules, secrets, required checks and all main coverage and native jobs.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

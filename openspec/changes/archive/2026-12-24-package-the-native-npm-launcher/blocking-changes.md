# Dependencies

## Blocked by

- [x] `signed-homebrew-releases` — complete checked release candidate and target archives *(archived 2026-10-09)*
- [x] `update-install-ownership` — update ownership preflight *(archived 2026-10-05)*
- [x] `opt-in-update-notice` — existing owner-specific advice *(archived 2026-10-06)*

## Soft-blocked by

None.

## Siblings

`attest-final-release-bytes` checks signatures at the Release workflow boundary. Local package assembly consumes the established checked release inventory independently. `check-upstream-engine-evidence` concerns refreshing input pins before compilation.

# Dependencies

## Blocked by

- [x] `package-the-native-npm-launcher` — deterministic native and launcher tarballs, manager recognition and the loopback client fixture *(archived 2026-12-24)*
- [x] `gate-publication-on-staged-acceptance` — isolated candidate verification on native release hosts *(archived 2026-09-14)*
- [x] `signed-homebrew-releases` — signed candidate recovery and the existing ordinary installation jobs *(archived 2026-10-09)*
- [x] `conpty-native-input-fixture` — native terminal fixture for Windows *(archived 2026-10-08)*

## Soft-blocked by

None.

## Siblings

`attest-final-release-bytes` verifies signatures before staged acceptance. This check uses the complete candidate already selected for that gate. `check-upstream-engine-evidence` concerns new engine pins and adds no runtime dependency.

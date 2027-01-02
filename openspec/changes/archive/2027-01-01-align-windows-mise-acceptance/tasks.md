# Tasks

## 1. Native Windows activation

- [x] 1.1 Confirm the failure in Windows CI against the pinned mise source and identify a nonempty extension list that preserves a negative control.
- [x] 1.2 Assert both extension cases in `mise_acceptance.rs`, check the Windows test target with Clippy and retain native execution in the PR checks.

## Evidence

[The Windows x64 run](https://github.com/replygirl/kuru/actions/runs/53249811554/job/164904325256)
reached the missing-PATHEXT control after the installed file passed the path
and SHA-256 checks. Mise 2027.1.0 [fills absent and empty extension lists](https://github.com/jdx/mise/blob/v2027.1.0/src/env.rs)
before command resolution. An explicit `.CMD` list still excludes `.EXE`.
The fixture requires both exact version output with the default extensions and
a lookup failure with the restricted list.

`mise run //apps/kuru-tui:lint:windows` passed on macOS for the Windows x64
target. Native activation runs in PR CI. Staged release acceptance requires an
actual release candidate and was not run locally.

# Tasks

## 1. Absent target

- [x] 1.1 Reproduce the missing-asset traffic with pinned mise against an isolated fixture and compare the tags with the Windows log and upstream source.
- [x] 1.2 Check the exact fallback GETs in `mise_acceptance.rs`, return 404 for those missing tags, retain rejection of other requests and run Windows-target Clippy.

## Evidence

[The Windows check](https://github.com/replygirl/kuru/actions/runs/53252596040/job/164913256945)
passed the first five scenarios including activation and checksum rejection.
It reached the unrecognized `kuru%400.15.0` request in the missing-target
scenario. Mise's [tag candidates](https://github.com/jdx/mise/blob/v2027.1.0/src/backend/static_helpers.rs)
include both the short and full repository names.

On macOS Arm64, mise 2027.1.0 ran with empty configuration and cache roots,
the fixture's URL replacements and a loopback release lacking the host target.
It requested exactly four tags in order, `v0.15.0`, `0.15.0`,
`kuru%400.15.0` and `replygirl%2Fkuru%400.15.0`. Both `mise use` and
`mise which kuru` exited 1. No other routes or authentication were observed.

`mise run //apps/kuru-tui:lint:windows` passed for Windows x64. PR CI
exercises the full fixture natively. Staged acceptance requires a release
candidate and was not run locally.

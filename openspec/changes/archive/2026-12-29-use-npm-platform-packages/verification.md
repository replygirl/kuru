# Verification

## 1. Shared lock and offline launcher [critical]

- [x] 1.1 @regression (agent) Check actual generated tarballs before and after the change -> `packages_pin_the_exact_release_images_by_name` first failed on `npm:@replygirl/kuru@1.2.3-darwin-arm64` versus `1.2.3`. After the change all seven ordinary npm integration cases passed, including deterministic archives, all five payloads and staging rejection.
- [x] 1.2 @integration (agent) Replay one clean lock on the isolated registry -> Delivery's `test:npm` passed with npm 12.2.0. All five native entries carried OS, CPU and applicable glibc metadata. Five clean `npm ci` installs with platform overrides fetched exactly the launcher and selected tarball without changing the lock. The musl case fetched only the launcher. The separate pnpm 10.17.1 install and offline run also passed on macOS Arm64.
- [x] 1.3 @e2e (agent) Run the native npm terminal fixture on this host -> On macOS Arm64 `test:npm:native` installed the optimized 118 MiB Kuru binary. The installed bytes matched, version and failure output passed, native self-update refused the npm installation, a cold offline conversation returned a reply and the real terminal restored its state after `/quit`.
- [x] 1.4 @unit (agent) Verify package-manager ownership and launcher failures -> Both delivery library tests selected by `--lib npm` passed for the legacy name, exact platform name, wrong target, unrelated name and an alias under mise. The installed launcher refused mismatched names, versions, targets and sizes, unsupported architecture and an absent dependency despite a valid package higher up.

## 2. Release and migration [critical]

- [x] 2.1 @integration (agent) Exercise separate loopback documents and simulated OIDC -> All nine `test:npm:publish` cases passed. The client exchanged identities per package, accepted three minutes of simulated lag, resumed after two uploads and a lost response, and wrote the launcher last. Conflicting bytes, a misnamed tarball, unexpected tags, missing packages and a newer platform release failed closed.
- [x] 2.2 @runtime (agent) Verify public setup separately from fixtures -> On 2026-12-29 all five new public `0.0.0-registration.0` versions matched the local registration SHA-512 values. They contained only a manifest, README and license. npm assigned both `registration` and `latest` on these names. `npm trust list` confirmed GitHub Actions, `replygirl/kuru`, `release.yml`, environment `npm` and direct publication for all six names. The temporary login was revoked. Anonymous preflight for a prospective 0.13.1 passed against all six records, with the launcher still on 0.13.0. The first trusted upload requires the merged Release workflow.
- [x] 2.3 @integration (agent) Check release contracts, CI wiring, formatting, lint and user documentation -> Delivery's `test:release-contracts`, delivery and TUI lint, `lint:tooling` including actionlint, `format:check`, `docs:check` and `cospec:managed:check` passed. With five synthetic target inputs, the Rust assembly and npm packaging commands produced six archives whose identities and SHA-512 sums passed the JavaScript publisher's checks.

## Scope of evidence

An isolated macOS lock from public 0.13.0 already retained five optional
aliases. An npm 12.2.0 Linux x64 glibc dry run selected the launcher and
Linux dependency. The new test measures actual tarball requests against
loopback for the named packages.

Linux and Windows execution and the combined 95% coverage gate run in CI.
Platform overrides only test selection on this host. Production publication,
deployment and verification of the new public binaries require a reviewed
merge and the Release workflow on main.

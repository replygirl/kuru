# Dependency audit

Releases were checked on 2026-10-05 against the official crates.io sparse registry, npm registry, upstream GitHub releases and mise release metadata. Direct dependencies are exactly pinned; lockfiles resolve their compatible transitive dependencies. Rust dependencies use stable releases. The docs app follows cospec's VitePress 2 preview architecture and pins the latest available alpha explicitly.

The Dolt change checked SQLx 0.9.0, UUID 1.26.1 and full Dolt 2.3.3 on
2026-09-10. The memory package's catalog records the measured native archive,
executable and license digests for each cataloged target. The Windows change
also pins the native API bindings, strict ZIP codec and ConPTY test driver below.
The bundled engine moved to full Dolt 2.3.4 (release commit `373301a5`) on
2026-09-27 for its `journal_writer` bootstrap fix on cancelled contexts
([dolthub/dolt#11796](https://github.com/dolthub/dolt/pull/11796)) and its
manifest-root preservation during automatic garbage collection
([dolthub/dolt#11747](https://github.com/dolthub/dolt/issues/11747)). The four
upstream archives were re-pinned from the v2.3.4 release assets; their
`LICENSES` payload is byte-identical to 2.3.3. The Windows arm64 entry builds
from Go module `v0.40.5-0.20260914203517-373301a56c9a`, and its archive pins
are committed from the reproducible linux-x64 build.
It moved to full Dolt 2.3.5 (release commit `ad65af6c`) on 2026-09-27
because 2.3.5 is the current upstream release (published 2026-09-16); its
release notes contain nothing aimed at the storage path, and it is not
claimed to fix the macOS uncertain-write failure, which already recurred on
2.3.4. The four upstream archives were re-pinned from the v2.3.5 release
assets; their `LICENSES` payload is byte-identical to 2.3.4. The Windows
arm64 entry builds from Go module `v0.40.5-0.20260916160725-ad65af6cc937`,
and its archive pins come from the reproducible linux-x64 build.
The offline tokenizer addition checked `tiktoken-rs` 0.12.0 on 2026-09-22;
its embedded `o200k_base.tiktoken` SHA-256 matches [OpenAI's published
asset hash](https://github.com/openai/tiktoken/blob/main/tiktoken_ext/openai_public.py),
`446a9538cb6c348e3516120d7c08b09f57c36495e2acfffe59a5bf8b0cfb1a2d`.
The 0.12.1 update, checked on 2026-09-26, embeds the same asset bytes and MIT
license. The connector package carries the crate and asset MIT attributions in
`THIRD_PARTY_NOTICES.md`.

The advisory patch of 2026-10-20 moved the strict ZIP codec's `zip` pin to
9.0.5 and resolved the transitive `rustls` entry to 0.23.46. RustSec reported
RUSTSEC-2026-0367, 0368 and 0369 against `zip` 8.6.0 (all in its extraction
path, which Kuru never calls) and RUSTSEC-2026-0346 through 0349 against
`rustls` 0.23.45. Kuru uses only the ZIP writer with `deflate-flate2`; the
9.0 release keeps that writer API and feature name, and the lockfile change
is limited to the two package entries plus the `nix` crate that `zip` 9
requires on macOS and BSD targets for permission handling; `Cargo.lock`
records that edge for every target.

## Rust dependencies

Both Linux credential paths share `zbus` 6.12.0, verified on 2026-12-31 for
x86_64 and Arm64. It addresses
[RUSTSEC-2026-0752](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0752.md)
and retains the fixes for
[RUSTSEC-2026-0740](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0740.md)
and
[RUSTSEC-2026-0724](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0724.md).
The lockfile keeps `zruntime` 0.2 for `secret-service` 6.0 and resolves
`zruntime` 0.3 for `zbus`.

The `keyring` v1 facade still selects the older Secret Service adapter, so
`kuru-platform` selects its native stores directly through `keyring-core`.
When refreshing these pins, check that the adapter and the noninteractive
client still share one patched D-Bus dependency. Existing credential names
and record formats are unchanged.

The December 6 release audit refresh updates the affected ZIP, SQLite, TLS,
URL, Markdown and MCP dependency paths. `Cargo.lock` records `ctutils` 0.4.9,
`libsqlite3-sys` 0.40.0, `pulldown-cmark` 0.13.6, `rmcp` 3.12.1,
`rustls` 0.23.48, `rustls-webpki` 0.103.17 and `webpki-root-certs` 1.0.12.

| Dependency | Latest stable pin | Registry |
| --- | --- | --- |
| `anyhow` | `1.0.104` | [sparse index](https://index.crates.io/an/yh/anyhow) |
| `async-trait` | `0.1.92` | [sparse index](https://index.crates.io/as/yn/async-trait) |
| `serde` | `1.0.229` | [sparse index](https://index.crates.io/se/rd/serde) |
| `serde_json` | `1.0.157` | [sparse index](https://index.crates.io/se/rd/serde_json) |
| `toml` | `1.1.6+spec-1.1.0` | [sparse index](https://index.crates.io/to/ml/toml) |
| `rusqlite` | `0.43.0` | [sparse index](https://index.crates.io/ru/sq/rusqlite) |
| `uuid` | `1.27.0` | [sparse index](https://index.crates.io/uu/id/uuid) |
| `sqlx` | `0.9.0` | [sparse index](https://index.crates.io/sq/lx/sqlx) |
| `sha2` | `0.11.0` | [sparse index](https://index.crates.io/sh/a2/sha2) |
| `tokio` | `1.53.2` | [sparse index](https://index.crates.io/to/ki/tokio) |
| `reqwest` | `0.13.5` | [sparse index](https://index.crates.io/re/qw/reqwest) |
| `tiktoken-rs` | `0.12.1` | [sparse index](https://index.crates.io/ti/kt/tiktoken-rs) |
| `candle-core` | `0.11.1` | [sparse index](https://index.crates.io/ca/nd/candle-core) |
| `candle-nn` | `0.11.1` | [sparse index](https://index.crates.io/ca/nd/candle-nn) |
| `tokenizers` | `0.23.2` | [sparse index](https://index.crates.io/to/ke/tokenizers) |
| `rayon` | `1.12.0` | [sparse index](https://index.crates.io/ra/yo/rayon) |
| `futures` | `0.3.34` | [sparse index](https://index.crates.io/fu/tu/futures) |
| `axum` | `0.8.9` | [sparse index](https://index.crates.io/ax/um/axum) |
| `tower` | `0.5.3` | [sparse index](https://index.crates.io/to/we/tower) |
| `ratatui` | `0.30.2` | [sparse index](https://index.crates.io/ra/ta/ratatui) |
| `crossterm` | `0.29.0` | [sparse index](https://index.crates.io/cr/os/crossterm) |
| `clap` | `4.6.7` | [sparse index](https://index.crates.io/cl/ap/clap) |
| `tempfile` | `3.27.0` | [sparse index](https://index.crates.io/te/mp/tempfile) |
| `unicode-width` | `0.2.2` | [sparse index](https://index.crates.io/un/ic/unicode-width) |
| `similar` | `3.3.0` | [sparse index](https://index.crates.io/si/mi/similar) |
| `pulldown-cmark` | `0.13.6` | [sparse index](https://index.crates.io/pu/ll/pulldown-cmark) |
| `url` | `2.5.9` | [sparse index](https://index.crates.io/3/u/url) |
| `cap-std` | `4.0.3` | [sparse index](https://index.crates.io/ca/p-/cap-std) |
| `cap-fs-ext` | `4.0.3` | [sparse index](https://index.crates.io/ca/p-/cap-fs-ext) |
| `nix` | `0.31.3` | [sparse index](https://index.crates.io/3/n/nix) |
| `base64` | `0.23.1` | [sparse index](https://index.crates.io/ba/se/base64) |
| `rustix` | `1.1.5` | [sparse index](https://index.crates.io/ru/st/rustix) |
| `vt100` | `0.16.2` | [sparse index](https://index.crates.io/vt/10/vt100) |
| `tar` | `0.4.46` | [sparse index](https://index.crates.io/3/t/tar) |
| `flate2` | `1.1.10` | [sparse index](https://index.crates.io/fl/at/flate2) |
| `zip` | `9.9.0` | [sparse index](https://index.crates.io/3/z/zip) |
| `crc32fast` | `1.5.2` | [sparse index](https://index.crates.io/cr/c3/crc32fast) |
| `windows-sys` | `0.61.2` | [sparse index](https://index.crates.io/wi/nd/windows-sys) |
| `portable-pty` (Windows terminal tests) | `0.9.0` | [sparse index](https://index.crates.io/po/rt/portable-pty) |
| `scraper` | `0.27.0` | [sparse index](https://index.crates.io/sc/ra/scraper) |
| `roxmltree` | `0.21.1` | [sparse index](https://index.crates.io/ro/xm/roxmltree) |
| `jsonschema` (core schema tests) | `0.58.5` | [sparse index](https://index.crates.io/js/on/jsonschema) |

## Development tools

| Tool | Stable pin |
| --- | --- |
| `rust` | `1.99.0` |
| `github:aligned-team/cospec` | `1.0.0` |
| `aqua:jdx/hk` | `2.5.0` |
| `aqua:tamasfe/taplo` | `0.10.0` |
| `aqua:koalaman/shellcheck` | `0.11.0` |
| `aqua:rhysd/actionlint` | `1.7.12` |
| `aqua:taiki-e/cargo-llvm-cov` | `0.9.1` |
| `mr-boxington` | `1.22.0` |
| `cargo:cargo-audit` (delivery package) | `0.22.2` |
| Node (docs app only) | `26.10.0` |
| npm (docs app only) | `12.2.0` |
| VitePress (docs app) | `2.0.0-alpha.20` |
| `vitepress-plugin-llms` (docs app) | `1.14.0` |
| `oxfmt` (docs app) | `0.70.0` |
| `oxlint` (docs app) | `1.85.0` |
| Cocogitto (delivery package) | `7.0.0` |
| Communiqué (delivery package) | [1.12.0](https://github.com/jdx/communique/releases/tag/v1.12.0) (2026-12-28 refresh) |
| mise (CI; root `min_version` soft) | `2026.9.18` |

mr-boxington's exact pin and signed lock entries cover every supported platform.

Mise is excluded from this update. Every workflow continues to install mise `2026.9.18` (2026-09-30). Root `min_version` is `{ hard = "2026.9.13", soft = "2026.9.18" }`:
Homebrew's `mise` formula was 2026.9.15 on 2026-10-01, so a hard 2026.9.18
floor would reject a package-manager installation, and lockfile behavior was
measured identical from 2026.9.13 through 2026.9.18. The locks stay at lockfile
revision 1 so that floor can read them; see
[dependency and release updates](development.md#dependency-and-release-updates).
Raise mise in its own change, updating these together: the root `mise.toml`
`min_version`; every `jdx/mise-action` `version:` input in the bundle-build, CI,
quality, native-tests and release workflows; `WORKFLOW_MISE_VERSION` in
`packages/kuru-delivery/src/published_windows.rs`; the delivery tests
`tests/release_workflow.rs`, `tests/support/mise_acceptance.rs` and the
`tests/repo_validation.rs` workflow fixtures; the mise CLI citations in
`src/repo/workflows.rs` after rechecking them; every `mise.lock` through the
documented refresh; and the minimum mise version stated in development and
installation docs.

The [cospec 1.0.0 release](https://github.com/aligned-team/cospec/releases/tag/v1.0.0) embeds OpenSpec 1.17.0 in its standalone executable and supplies native archives for all five maintainer targets, including Windows Arm64. See [development](development.md#change-workflow) for the pinned workflow and strict scenario checks.

`cargo-audit` is scoped to delivery's advisory quality tasks. It scans only the
current workspace root `Cargo.lock` against an explicitly refreshed RustSec database;
the ordinary task runs offline with database fetch and yanked-package index
checks disabled. It does not enforce licenses, source policy or general
dependency bans. The package's audit configuration has no ignored advisory IDs:
an advisory failure needs a dependency correction, or a separate reviewed
exception with the exact RustSec identifier and rationale.

The scanner runs from delivery's owned `.cargo/audit.toml` and replaces any
inherited Cargo Home with an empty temporary directory. This isolates
cargo-audit configuration lookup so a user's Cargo Home audit policy cannot
change the repository scan.

The delivery task installs the Rust source tool through mise's Cargo backend at
the exact `0.22.2` pin with Cargo's locked resolution and default features
disabled; see [mise's Cargo backend options](https://mise.jdx.dev/dev-tools/backends/cargo.html#default-features).
Refresh the public database in an isolated absolute directory, then scan it:

```sh
mise run //packages/kuru-delivery:setup:advisories
KURU_ADVISORY_DB=/absolute/private/kuru-rustsec-db \
  mise run //packages/kuru-delivery:audit:advisories:refresh
KURU_ADVISORY_DB=/absolute/private/kuru-rustsec-db \
  mise run //packages/kuru-delivery:audit:advisories
```

The refresh command records the checked detached RustSec revision and commit
time. The offline scan rejects a dirty, foreign, non-detached, or database
revision older than 90 days; refresh it again rather than bypassing the
freshness check. The database is public advisory data, never a project or user
credential store.

The docs app selects npm `12.2.0` separately because Node `26.10.0` bundles
npm `11.19.1`. Its app-owned mise alias retains npm's PATH priority over Node's
bundled copy, and the tool option pins the official tarball's SHA-512 digest.
The npm backend does not supply per-platform archive URLs or attestations in
mise.lock; its exact version and explicit checksum remain authoritative.
[npm's declared Node range](https://registry.npmjs.org/npm/12.2.0) includes
26.10.0. A clean locked installation selects these versions; dependency lifecycle
scripts retain npm 12's default-deny policy, including optional `fsevents`.

## CI actions

All actions are pinned to the immutable commit for the latest stable release.

| Action | Release | Commit |
| --- | --- | --- |
| `actions/checkout` | [`v7.0.1`](https://github.com/actions/checkout/releases/tag/v7.0.1) | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `jdx/mise-action` | [`v4.3.0`](https://github.com/jdx/mise-action/releases/tag/v4.3.0) | `c2a87611a18de5b3828c5652fe268e992400cb5c` |
| `actions/upload-artifact` | [`v7.0.1`](https://github.com/actions/upload-artifact/releases/tag/v7.0.1) | `043fb46d1a93c77aae656e7c1c64a875d1fc6a0a` |
| `actions/download-artifact` | [`v8.0.1`](https://github.com/actions/download-artifact/releases/tag/v8.0.1) | `3e5f45b2cfb9172054b4087a40e8e0b5a5461e7c` |
| `Swatinem/rust-cache` | [`v2.9.2`](https://github.com/Swatinem/rust-cache/releases/tag/v2.9.2) | `6323deb102c322ba6fcbdcafc7e3dddab59af2b6` |

The reqwest 0.13 upgrade changes its TLS feature name to `rustls`; the capability filesystem crates move together to 4.0.3. Rust 1.99.0 is shared by mise and rust-toolchain.toml. Re-run format, lint, protocol tests and coverage after future updates instead of assuming minor version changes are compatible.

## Upstream transitive constraints

All direct Rust pins are the latest stable releases. Cargo's full update resolves
transitives to the latest compatible releases. Latest Axum 0.8.9 pins
`matchit = 0.8.4` exactly, preventing 0.8.6; a `cargo update --precise` probe
confirmed this constraint. The lockfile retains the supported resolution rather
than overriding an upstream requirement with an unreviewed fork.

Ratatui enables only its Crossterm 0.29 backend and layout cache. Disabling
unused default widgets/backends removed the older optional termwiz/sha2 and
pinned generic-array chain from the lockfile.

OpenAI authentication and model requests use Kuru's Rust connector package and
the existing HTTP, cryptography and private-filesystem dependencies. Codex CLI
and app-server are no longer runtime or development-tool prerequisites for
these providers. No separate harness is installed or bundled. Node and npm
remain scoped to the documentation app.

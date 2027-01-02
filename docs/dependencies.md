# Dependency audit

The audit uses the crates.io sparse registry, npm registry and upstream GitHub release metadata. Direct dependencies are exactly pinned; lockfiles resolve their compatible transitive dependencies. Rust dependencies use stable releases. The docs app follows cospec's VitePress 2 preview architecture and pins the latest available alpha explicitly.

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

Tool versions, npm packages and action release tags were checked on 2027-01-02.
All action pins use the commit resolved from the release tag, including the
Homebrew workflow template.

| Tool | Version |
| --- | --- |
| `rust` | `1.99.0` |
| `github:aligned-team/cospec` | `1.0.2` |
| `aqua:jdx/hk` | `2.20.0` |
| `aqua:tamasfe/taplo` | `0.10.0` |
| `aqua:koalaman/shellcheck` | `0.12.0` |
| `aqua:rhysd/actionlint` | `1.7.12` |
| `aqua:taiki-e/cargo-llvm-cov` | `0.9.4` |
| `mr-boxington` | `2.7.2` |
| `cargo:cargo-audit` (delivery package) | `0.23.0` |
| Node (docs and delivery) | `26.15.1` |
| npm (docs and delivery) | `12.2.3` |
| VitePress (docs app) | `2.0.0-alpha.21` |
| `vitepress-plugin-llms` (docs app) | `1.16.0` |
| `oxfmt` (docs app) | `0.85.0` |
| `oxlint` (docs app) | `1.100.0` |
| Cocogitto (delivery package) | `7.0.0` |
| Communiqué (delivery package) | [1.19.0](https://github.com/jdx/communique/releases/tag/v1.19.0) |
| mise (CI and root `min_version` soft) | `2027.1.0` |

mr-boxington's exact pin and signed lock entries cover every supported platform.

[mise 2027.1.0](https://github.com/jdx/mise/releases/tag/v2027.1.0) runs in CI
and is the recommended local version. The root keeps its 2026.9.13 minimum
for source builds. Use 2026.12.23 or newer for the full maintainer setup.
The locked npm checksum option resolves on 2026.12.23 and 2027.1.0, while
2026.9.13 and 2026.10.13 report a missing npm entry. Keep each package's
lockfile and refresh it with the CI version as described in
[dependency and release updates](development.md#dependency-and-release-updates).

The [cospec 1.0.2 release](https://github.com/aligned-team/cospec/releases/tag/v1.0.2) embeds OpenSpec 1.17.0 in its standalone executable and supplies native archives for all five maintainer targets, including Windows Arm64. See [development](development.md#change-workflow) for the pinned workflow and strict scenario checks.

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
the exact `0.23.0` pin with Cargo's locked resolution and default features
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

The docs and delivery tasks select npm `12.2.3` separately because Node `26.15.1` bundles
npm `11.21.3`. The shared mise alias selects the npm backend. Each
package pins the official tarball's SHA-512 digest in its own configuration.
The npm backend does not supply per-platform archive URLs or attestations in
mise.lock; its exact version and explicit checksum remain authoritative.
[npm's declared Node range](https://registry.npmjs.org/npm/12.2.3) includes
26.15.1. A clean locked installation selects these versions; dependency lifecycle
scripts retain npm 12's default-deny policy, including optional `fsevents`.

## CI actions

All actions are pinned to the immutable commit for the latest stable release.

| Action | Release | Commit |
| --- | --- | --- |
| `actions/attest` | [`v4.2.2`](https://github.com/actions/attest/releases/tag/v4.2.2) | `1e69f48acb82d1966a394da916b4c1698aa569d6` |
| `actions/cache/restore`, `actions/cache/save` | [`v6.1.0`](https://github.com/actions/cache/releases/tag/v6.1.0) | `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` |
| `actions/checkout` | [`v7.0.1`](https://github.com/actions/checkout/releases/tag/v7.0.1) | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `actions/configure-pages` | [`v6.0.0`](https://github.com/actions/configure-pages/releases/tag/v6.0.0) | `45bfe0192ca1faeb007ade9deae92b16b8254a0d` |
| `actions/create-github-app-token` | [`v3.5.0`](https://github.com/actions/create-github-app-token/releases/tag/v3.5.0) | `acaece7d8da19e4b5d04e168913c70a76932682e` |
| `actions/deploy-pages` | [`v5.0.1`](https://github.com/actions/deploy-pages/releases/tag/v5.0.1) | `368f82528645a54fb793d4d04e342629a3f51346` |
| `actions/download-artifact` | [`v8.0.2`](https://github.com/actions/download-artifact/releases/tag/v8.0.2) | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |
| `actions/upload-artifact` | [`v7.0.2`](https://github.com/actions/upload-artifact/releases/tag/v7.0.2) | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| `actions/upload-pages-artifact` | [`v5.0.1`](https://github.com/actions/upload-pages-artifact/releases/tag/v5.0.1) | `184611a949513b20f61dfa428290541c8711cfdf` |
| `Azure/artifact-signing-action` | [`v2.0.0`](https://github.com/Azure/artifact-signing-action/releases/tag/v2.0.0) | `c7ab2a863ab5f9a846ddb8265964877ef296ee82` |
| `azure/login` | [`v3.1.1`](https://github.com/azure/login/releases/tag/v3.1.1) | `dd104cccd42cbd608de2c6d3d0c5822097a29b4e` |
| `Homebrew/actions/setup-homebrew` | [`2026.12.28.1`](https://github.com/Homebrew/actions/releases/tag/2026.12.28.1) | `8cb84bb24421587dec8b6428eaff69339e71b29c` |
| `jdx/mise-action` | [`v5.9.1`](https://github.com/jdx/mise-action/releases/tag/v5.9.1) | `bc30249b41c81d3b2b854c6d75811b645312ae9f` |
| `Swatinem/rust-cache` | [`v2.9.3`](https://github.com/Swatinem/rust-cache/releases/tag/v2.9.3) | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |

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
remain scoped to documentation and delivery tasks.

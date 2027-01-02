# Dependency audit

The audit uses the crates.io sparse index, npm registry and upstream GitHub release
metadata. Manifests pin direct dependencies exactly. Lockfiles resolve compatible
transitive dependencies. Rust dependencies use stable releases. The docs app
follows cospec's VitePress 2 preview and pins the latest available alpha.

## Bundled engine

The [Dolt 2.9.1 release](https://github.com/dolthub/dolt/releases/tag/v2.9.1)
resolves to commit `2ed0f350835d77d1091a6da1a8e03649576549d4`. The memory
package's [manifest](../packages/kuru-memory/support/dolt-assets.json) records
the original macOS Arm64, Linux x64 and Arm64, and Windows x64 archives.
All four carry the same 1,216,684-byte LICENSES payload. The release digest
check passed for each asset. GitHub returned no public attestation listing
for those digests.

The Windows Arm64 build uses Dolt Go module
`v0.40.5-0.20261224014824-2ed0f350835d`, Go 1.27.5, ICU 79.1 and
llvm-mingw 20261215 (Clang 23.1.8) on Linux x64. The
[two clean builds](https://github.com/replygirl/kuru/actions/runs/53261945748/job/164942760852)
produced identical archives and pin records. See the
[upstream checks and reproducibility procedure](development.md#check-an-upstream-engine-pin-refresh).

Dolt 2.7 changed the format of persisted schema conflict artifacts. Older
engines cannot read those artifacts. Protect the original store when
testing upgrades and restores.

For a bounded history or note read, select the newest rows in descending
sequence order and reverse that result in the reader. With Dolt 2.9.1, an
outer ascending sort around a descending limited subquery returned the
oldest rows. The memory tests check the recent suffix on both the live
branch and a candidate.

Keep binary keys and namespaces out of text functions. Dolt 2.9.1 tries
to decode even unrelated VARBINARY rows passed to `LEFT` or `RIGHT`.
Use byte bounds for prefix scans and binary suffix comparisons for
legacy topology and mode keys. The v1 upgrade tests verify that the
original bytes survive migration and reopening.

## Application assets

The offline tokenizer addition checked `tiktoken-rs` 0.12.0 on 2026-09-22;
its embedded `o200k_base.tiktoken` SHA-256 matches [OpenAI's published
asset hash](https://github.com/openai/tiktoken/blob/main/tiktoken_ext/openai_public.py),
`446a9538cb6c348e3516120d7c08b09f57c36495e2acfffe59a5bf8b0cfb1a2d`.
The 0.12.2 update, checked on 2027-01-02, embeds the same asset bytes and MIT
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

Both Linux credential paths share `zbus` 6.12.0, verified on 2027-01-02 for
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

On 2027-01-02 all 92 external workspace dependencies matched the latest
stable, non-yanked releases in the crates.io index.

Local permission review uses `tokenizers` 1.0.1 with support for converting
the pinned v1 JSON, BPE, normalization and regex splitting. Candle still
requires `tokenizers` 0.23, so both releases appear in the lock. The CLI
uses the matching 8.0.0 releases of the usage libraries. Speech notices include
the revised Flite code and data attributions from `flite-rs` 0.3.1.

| Dependency | Stable pin | Registry |
| --- | --- | --- |
| `anyhow` | `1.0.106` | [sparse index](https://index.crates.io/an/yh/anyhow) |
| `apple-native-keyring-store` | `1.0.3` | [sparse index](https://index.crates.io/ap/pl/apple-native-keyring-store) |
| `async-trait` | `0.1.96` | [sparse index](https://index.crates.io/as/yn/async-trait) |
| `axum` | `0.8.9` | [sparse index](https://index.crates.io/ax/um/axum) |
| `base64` | `0.23.1` | [sparse index](https://index.crates.io/ba/se/base64) |
| `candle-core` | `0.11.1` | [sparse index](https://index.crates.io/ca/nd/candle-core) |
| `candle-nn` | `0.11.1` | [sparse index](https://index.crates.io/ca/nd/candle-nn) |
| `cap-fs-ext` | `4.0.3` | [sparse index](https://index.crates.io/ca/p-/cap-fs-ext) |
| `cap-std` | `4.0.3` | [sparse index](https://index.crates.io/ca/p-/cap-std) |
| `chacha20poly1305` | `0.11.0` | [sparse index](https://index.crates.io/ch/ac/chacha20poly1305) |
| `clap` | `4.6.10` | [sparse index](https://index.crates.io/cl/ap/clap) |
| `crc32fast` | `1.5.6` | [sparse index](https://index.crates.io/cr/c3/crc32fast) |
| `crossterm` | `0.29.0` | [sparse index](https://index.crates.io/cr/os/crossterm) |
| `flatbuffers` | `26.12.11` | [sparse index](https://index.crates.io/fl/at/flatbuffers) |
| `flate2` | `1.2.0` | [sparse index](https://index.crates.io/fl/at/flate2) |
| `flite-rs` | `0.3.1` | [sparse index](https://index.crates.io/fl/it/flite-rs) |
| `futures` | `0.3.34` | [sparse index](https://index.crates.io/fu/tu/futures) |
| `getrandom` | `0.4.4` | [sparse index](https://index.crates.io/ge/tr/getrandom) |
| `grep-matcher` | `0.1.10` | [sparse index](https://index.crates.io/gr/ep/grep-matcher) |
| `grep-regex` | `0.1.15` | [sparse index](https://index.crates.io/gr/ep/grep-regex) |
| `grep-searcher` | `0.1.18` | [sparse index](https://index.crates.io/gr/ep/grep-searcher) |
| `hmac` | `0.13.0` | [sparse index](https://index.crates.io/hm/ac/hmac) |
| `httpdate` | `1.0.4` | [sparse index](https://index.crates.io/ht/tp/httpdate) |
| `ignore` | `0.4.35` | [sparse index](https://index.crates.io/ig/no/ignore) |
| `image` | `0.25.10` | [sparse index](https://index.crates.io/im/ag/image) |
| `jsonschema` | `0.68.0` | [sparse index](https://index.crates.io/js/on/jsonschema) |
| `keyring-core` | `1.1.1` | [sparse index](https://index.crates.io/ke/yr/keyring-core) |
| `landlock` | `0.4.8` | [sparse index](https://index.crates.io/la/nd/landlock) |
| `mac-stat` | `1.1.0` | [sparse index](https://index.crates.io/ma/c-/mac-stat) |
| `maudio` | `0.1.16` | [sparse index](https://index.crates.io/ma/ud/maudio) |
| `nix` | `0.32.0` | [sparse index](https://index.crates.io/3/n/nix) |
| `objc2` | `0.6.5` | [sparse index](https://index.crates.io/ob/jc/objc2) |
| `objc2-app-kit` | `0.3.2` | [sparse index](https://index.crates.io/ob/jc/objc2-app-kit) |
| `objc2-foundation` | `0.3.2` | [sparse index](https://index.crates.io/ob/jc/objc2-foundation) |
| `portable-pty` | `0.9.0` | [sparse index](https://index.crates.io/po/rt/portable-pty) |
| `proc-macro2` | `1.0.113` | [sparse index](https://index.crates.io/pr/oc/proc-macro2) |
| `pulldown-cmark` | `0.13.6` | [sparse index](https://index.crates.io/pu/ll/pulldown-cmark) |
| `ratatui` | `0.30.2` | [sparse index](https://index.crates.io/ra/ta/ratatui) |
| `rayon` | `1.12.0` | [sparse index](https://index.crates.io/ra/yo/rayon) |
| `rcgen` | `0.14.12` | [sparse index](https://index.crates.io/rc/ge/rcgen) |
| `regex` | `1.13.2` | [sparse index](https://index.crates.io/re/ge/regex) |
| `reqwest` | `0.13.6` | [sparse index](https://index.crates.io/re/qw/reqwest) |
| `roest-whisper` | `0.2.0` | [sparse index](https://index.crates.io/ro/es/roest-whisper) |
| `roxmltree` | `0.21.3` | [sparse index](https://index.crates.io/ro/xm/roxmltree) |
| `rusqlite` | `0.44.0` | [sparse index](https://index.crates.io/ru/sq/rusqlite) |
| `rustix` | `1.1.7` | [sparse index](https://index.crates.io/ru/st/rustix) |
| `rustls-native-certs` | `0.8.5` | [sparse index](https://index.crates.io/ru/st/rustls-native-certs) |
| `scraper` | `0.29.0` | [sparse index](https://index.crates.io/sc/ra/scraper) |
| `seccompy` | `0.1.1` | [sparse index](https://index.crates.io/se/cc/seccompy) |
| `secret-service` | `6.0.0` | [sparse index](https://index.crates.io/se/cr/secret-service) |
| `security-framework` | `3.7.0` | [sparse index](https://index.crates.io/se/cu/security-framework) |
| `serde` | `1.0.230` | [sparse index](https://index.crates.io/se/rd/serde) |
| `serde_json` | `1.0.158` | [sparse index](https://index.crates.io/se/rd/serde_json) |
| `serde_yaml_ng` | `0.10.0` | [sparse index](https://index.crates.io/se/rd/serde_yaml_ng) |
| `sha2` | `0.11.3` | [sparse index](https://index.crates.io/sh/a2/sha2) |
| `shell-words` | `1.1.1` | [sparse index](https://index.crates.io/sh/el/shell-words) |
| `similar` | `3.3.0` | [sparse index](https://index.crates.io/si/mi/similar) |
| `sqlx` | `0.9.1` | [sparse index](https://index.crates.io/sq/lx/sqlx) |
| `sqlx-core` | `0.9.1` | [sparse index](https://index.crates.io/sq/lx/sqlx-core) |
| `symphonia` | `0.6.1` | [sparse index](https://index.crates.io/sy/mp/symphonia) |
| `symphonia-opus` | `0.1.3` | [sparse index](https://index.crates.io/sy/mp/symphonia-opus) |
| `syn` | `3.0.15` | [sparse index](https://index.crates.io/3/s/syn) |
| `sysinfo` | `0.40.5` | [sparse index](https://index.crates.io/sy/si/sysinfo) |
| `tar` | `0.4.47` | [sparse index](https://index.crates.io/3/t/tar) |
| `tempfile` | `3.27.0` | [sparse index](https://index.crates.io/te/mp/tempfile) |
| `tiktoken-rs` | `0.12.2` | [sparse index](https://index.crates.io/ti/kt/tiktoken-rs) |
| `time` | `0.3.55` | [sparse index](https://index.crates.io/ti/me/time) |
| `tokenizers` | `1.0.1` | [sparse index](https://index.crates.io/to/ke/tokenizers) |
| `tokio` | `1.55.1` | [sparse index](https://index.crates.io/to/ki/tokio) |
| `tokio-rustls` | `0.26.6` | [sparse index](https://index.crates.io/to/ki/tokio-rustls) |
| `tokio-tungstenite` | `0.30.0` | [sparse index](https://index.crates.io/to/ki/tokio-tungstenite) |
| `toml` | `1.2.3` | [sparse index](https://index.crates.io/to/ml/toml) |
| `tower` | `0.5.3` | [sparse index](https://index.crates.io/to/we/tower) |
| `tracing` | `0.1.45` | [sparse index](https://index.crates.io/tr/ac/tracing) |
| `tracing-subscriber` | `0.3.24` | [sparse index](https://index.crates.io/tr/ac/tracing-subscriber) |
| `unicode-normalization` | `0.1.26` | [sparse index](https://index.crates.io/un/ic/unicode-normalization) |
| `unicode-segmentation` | `1.14.0` | [sparse index](https://index.crates.io/un/ic/unicode-segmentation) |
| `unicode-width` | `0.2.3` | [sparse index](https://index.crates.io/un/ic/unicode-width) |
| `url` | `2.5.9` | [sparse index](https://index.crates.io/3/u/url) |
| `usage-argv` | `8.0.0` | [sparse index](https://index.crates.io/us/ag/usage-argv) |
| `usage-cli` | `8.0.0` | [sparse index](https://index.crates.io/us/ag/usage-cli) |
| `usage-lib` | `8.0.0` | [sparse index](https://index.crates.io/us/ag/usage-lib) |
| `uuid` | `1.30.1` | [sparse index](https://index.crates.io/uu/id/uuid) |
| `vt100` | `0.18.1` | [sparse index](https://index.crates.io/vt/10/vt100) |
| `windows-native-keyring-store` | `1.1.0` | [sparse index](https://index.crates.io/wi/nd/windows-native-keyring-store) |
| `windows-sys` | `0.101.0` | [sparse index](https://index.crates.io/wi/nd/windows-sys) |
| `wl-clipboard-rs` | `0.9.5` | [sparse index](https://index.crates.io/wl/-c/wl-clipboard-rs) |
| `x11rb` | `0.14.0` | [sparse index](https://index.crates.io/x1/1r/x11rb) |
| `zbus` | `6.12.0` | [sparse index](https://index.crates.io/zb/us/zbus) |
| `zbus-secret-service-keyring-store` | `2.1.1` | [sparse index](https://index.crates.io/zb/us/zbus-secret-service-keyring-store) |
| `zeroize` | `1.9.2` | [sparse index](https://index.crates.io/ze/ro/zeroize) |
| `zip` | `9.10.1` | [sparse index](https://index.crates.io/3/z/zip) |

## Development tools

Tool versions, npm packages and action release tags were checked on 2027-01-02.
All action pins use the commit resolved from the release tag, including the
Homebrew workflow template.

| Tool | Version |
| --- | --- |
| `rust` | `1.101.0` |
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
| mise (CI and root `min_version`) | `2027.1.1` |

mr-boxington's exact pin and signed lock entries cover every supported platform.

CI uses [mise 2027.1.1](https://github.com/jdx/mise/releases/tag/v2027.1.1).
The checkout requires that version or newer for both source builds and
maintainer setup. Keep each package's lockfile and refresh it with the CI
version as described in
[dependency and release updates](development.md#dependency-and-release-updates).

The [cospec 1.0.2 release](https://github.com/aligned-team/cospec/releases/tag/v1.0.2) embeds OpenSpec 1.17.0 in its standalone executable and supplies native archives for all five maintainer targets, including Windows Arm64. See [development](development.md#change-workflow) for the pinned workflow and strict scenario checks.

`cargo-audit` is scoped to delivery's advisory quality tasks. It scans only the
current workspace root `Cargo.lock` against an explicitly refreshed RustSec database;
the ordinary task runs offline with database fetch and yanked-package index
checks disabled. It does not enforce licenses, source policy or general
dependency bans. The package's audit configuration has no ignored advisory IDs:
an advisory failure needs a dependency correction, or a separate reviewed
exception with the exact RustSec identifier and rationale.

Quality and the pre-release check share the local RustSec action. Main push
CI can cache the pinned scanner for later runs. Every invocation still
refreshes the database in a fresh runner temporary directory, scans the
checked-out lockfile and checks that dependency locks stayed unchanged.
The cache contains no advisory database or scan result.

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

## Upstream transitive constraints

Cargo 1.101.0 resolved the highest compatible transitive versions for the
workspace minimum of Rust 1.98. The resolver reported six newer releases
outside upstream constraints. Axum 0.8.9 pins `matchit` to 0.8.4, and
`tk-encode` 0.1.1 requires the 2.3 series of ICU normalizer and properties
crates, which also constrains their data and collections crates.

Ratatui enables only its Crossterm 0.29 backend and layout cache. Disabling
unused default widgets/backends removed the older optional termwiz/sha2 and
pinned generic-array chain from the lockfile.

OpenAI authentication and model requests use Kuru's Rust connector package and
the existing HTTP, cryptography and private-filesystem dependencies. Codex CLI
and app-server are no longer runtime or development-tool prerequisites for
these providers. No separate harness is installed or bundled. Node and npm
remain scoped to documentation and delivery tasks.

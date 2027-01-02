# Verification

## 1. Engine provenance [critical]

- [x] 1.1 @integration (agent) Run bundle:verify-upstream and inspect the release, source and signing policy -> the verifier accepted the four original archives and commit shown below. The Linux x64 tool lock matched Go's download checksum and the llvm-mingw release digest. The Go module sum matched the public checksum database.
- [x] 1.2 @integration (agent) Check the Linux x64 Bundle build job and import the Windows Arm64 archive offline -> [Run 53261945748](https://github.com/replygirl/kuru/actions/runs/53261945748/job/164942760852) produced identical archives and records. The local bundle preparer accepted the selected archive with `--offline`, and the prepared file matched the input byte for byte. The repeated upstream receipt matched the proposed receipt exactly.

## 2. Bundled memory

- [x] 2.1 @runtime (agent) Provision Dolt 2.9.1 through bundle:prepare and prefetch on Apple Silicon and run the engine contract tests -> all nine test cases passed. Only same-host captures ran locally. The optional cross-OS capture input was absent.
- [x] 2.2 @integration (agent) Run the archive and delivery checks against the new asset manifest -> on macOS Arm64, 12 archive tests and 550 delivery tests passed, including the pinned import and refusal paths. Four optional delivery cases were ignored by the package task. Static and docs checks left the seven lockfiles unchanged.

## Existing session upgrade

Built the macOS Arm64 application at `ac09f6210` with Dolt 2.3.5 and
again with the upgraded libraries and Dolt 2.9.1. The isolated demo fixture
started with an empty PATH, empty project, private user configuration, data
and cache directories and offline memory. Both extracted engine sizes and
SHA-256 digests matched their respective manifests.

The old binary created and exported a session. The new binary reopened its
original revision unchanged and resumed the same session ID. A second turn
created a new revision. The session list retained the ID, the history query
found both revisions, and the JSONL export contained both test messages in
order. This checks a local source upgrade on an ordinary unsealed store.
Staged release and sealed-store acceptance have their own fixtures.

## Release review

Reviewed the [Dolt releases](https://github.com/dolthub/dolt/releases) from v2.4.0 through [v2.9.1](https://github.com/dolthub/dolt/releases/tag/v2.9.1) on 2027-01-02.

- 2.4 enforces UPDATE privileges on upserts and aligns SQL error codes with MySQL. Kuru keeps the reader on SELECT and uses its writer for state upserts.
- 2.5 permits transactions across branches and adds multi-branch commits. The server keeps `dolt_transaction_commit: false`. Kuru still operates on its selected view and does not opt in to committing all branches.
- 2.6 changes merge-base selection for long-lived branches. 2.7 changes persisted schema-conflict artifacts, which older engines cannot read. The application keeps its explicit conflict, recovery and promotion checks. Downgrading conflicted databases is outside this verification.
- 2.8 leaves squash merges staged. Kuru uses explicit no-commit, message or fast-forward merges. The engine now requires write privileges for additional procedures.
- 2.9 updates procedure privilege checks, GC handling and SQL result typing. 2.9.1 returns DECIMAL for SUM and AVG of exact values. The memory store has no SQL SUM or AVG projections. Keep the live migration, recovery, backup and candidate test paths as the behavioral checks.

The [release assets](https://github.com/dolthub/dolt/releases/tag/v2.9.1), [README](https://github.com/dolthub/dolt/blob/2ed0f350835d77d1091a6da1a8e03649576549d4/README.md) and [security policy](https://github.com/dolthub/dolt/blob/2ed0f350835d77d1091a6da1a8e03649576549d4/SECURITY.md) publish no separate signature or signing procedure for these archives. GitHub returned no public attestation listing for any of the four archive digests. The check verifies release membership, source and SHA-256. It conveys no upstream attestation.

## Upstream evidence

`mise run //packages/kuru-memory:bundle:verify-upstream -- --archives <original-archive-directory>`

```json
{
  "archives": [
    {
      "archive": "dolt-darwin-arm64.tar.gz",
      "evidence": "no-public-listing",
      "sha256": "9774d944d6a36cafba581b5a34657985da1833e1e85888bee37dee534421c1e0",
      "target": "aarch64-apple-darwin",
      "verified_attestations": 0
    },
    {
      "archive": "dolt-linux-arm64.tar.gz",
      "evidence": "no-public-listing",
      "sha256": "47e97a089555bc77241ebd03562b1617d529dc60d8b45dfe1f94fc69b0ec13ef",
      "target": "aarch64-unknown-linux-gnu",
      "verified_attestations": 0
    },
    {
      "archive": "dolt-linux-amd64.tar.gz",
      "evidence": "no-public-listing",
      "sha256": "1fec77161092096c88d5e8cc3be777316041c1c45bd9f12df974829cdd64fe73",
      "target": "x86_64-unknown-linux-gnu",
      "verified_attestations": 0
    },
    {
      "archive": "dolt-windows-amd64.zip",
      "evidence": "no-public-listing",
      "sha256": "bd4eda2b2cbef0f07ab1387ebf41f878f1063068613980fa9dc52ccd9eae7f00",
      "target": "x86_64-pc-windows-msvc",
      "verified_attestations": 0
    }
  ],
  "commit": "2ed0f350835d77d1091a6da1a8e03649576549d4",
  "release": "v2.9.1",
  "repository": "dolthub/dolt"
}
```

## Windows Arm64 reproducibility

[Bundle build 53261945748](https://github.com/replygirl/kuru/actions/runs/53261945748/job/164942760852) ran the recipe at
`1268663ef77f15e5697a582b5102b23c7176288e` on Linux x64. The two
fresh private builds with Go 1.27.5 and Clang 23.1.8 produced byte-identical
ZIPs and pin records. The lock check passed. This first run measured the
inputs for the Windows Arm64 pin. The pull request workflow repeats the
build with that pin enforced.

The GitHub artifact transport (18451920736, 35,098,182 bytes) matched
`sha256:9a7739d567917a398139a6a56e16fc275ad429dd9d002d673130510e2477dc12`.
I checked the selected target, authoritative flag, compiler versions, archive
inventory, checksum file, Arm64 PE machine type, sizes and SHA-256 of each
member. The unpacked payload totals 120,013,202 bytes.

| Input | Bytes | SHA-256 |
| --- | ---: | --- |
| `dolt-windows-arm64.zip` | 41,389,331 | `6efa8e9900d0f2a6e67159c1b52a1064e93a0677f1d2bbc97070aae51407a1ad` |
| `bin/dolt.exe` | 118,741,504 | `11cb1d9c45841c76d2fbd37966dd484ed64865e9d74407a64d8f6dc04cd0fad3` |
| `LICENSES` | 1,216,684 | `1fb2657825bb1e5090358dad79335eb564add5240f018813a4ab4335e73396f1` |
| `LICENSE-ICU` | 27,718 | `e09827667e0bb3c808b2a463548ba814a5e6249b67353234d70c8dfc2bcc417d` |
| `LICENSE-LLVM` | 15,141 | `8d85c1057d742e597985c7d4e6320b015a9139385cff4cbae06ffc0ebe89afee` |
| `LICENSE-MINGW-W64-RUNTIME` | 12,155 | `1db8da07b436c68833c0673ffee3d9fcb2526047f3820b81661865dfedc79a1f` |

The local import used
`mise run //packages/kuru-memory:bundle:prepare -- --target aarch64-pc-windows-msvc --archive <verified-zip> --offline`.
The upstream check repeated after the pin change returned the identical
receipt above, SHA-256
`a9918209b82cb34dde96d0b6592533af71fc0a4c750155374b282d0e0a2282ba`.

## First pull request build

The draft at `1268663ef` built and packaged the optimized native application
on [Linux x64](https://github.com/replygirl/kuru/actions/runs/53261945979/job/164942809094),
[Windows x64](https://github.com/replygirl/kuru/actions/runs/53261945979/job/164942809248)
and [macOS Arm64](https://github.com/replygirl/kuru/actions/runs/53261945979/job/164942809268).
All three packaging jobs passed their lock checks. No release was published.

The overall draft check failed. Its delivery and memory tests required
the Windows Arm64 pins established above. The memory tests also exposed
the binary-key SQL failures on all three systems. The final revision
includes the measured pins and the corrected predicates. The required
pull request checks run again after these records are archived.

## Local package rerun

With the measured Windows Arm64 pin, updated ICU notice fixture and
binary-key fixes, `mise run //packages/kuru-memory:test` passed 1,047
cases on macOS Arm64. Six opt-in cases were ignored. This includes all
ten bundle build checks, target selection, real store migrations and
template creation across processes.

An earlier local run spanned a supervisor rebuild. The parent and child
both reported creating a test template. Template selection includes the
supervisor digest and the prepared snapshot changed during that run.
The full rerun held the sources steady and verified one creation and one
reuse. The test and snapshot checks remain unchanged.

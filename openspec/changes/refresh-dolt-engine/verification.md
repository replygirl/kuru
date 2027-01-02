# Verification

## 1. Engine provenance [critical]

- [x] 1.1 @integration (agent) Run bundle:verify-upstream and inspect the release, source and signing policy -> the verifier accepted the four original archives and commit shown below. The Linux x64 tool lock matched Go's download checksum and the llvm-mingw release digest. The Go module sum matched the public checksum database.
- [ ] 1.2 @integration (agent) Check the Linux x64 Bundle build job and import the Windows Arm64 archive offline -> two fresh builds agree and the local verifier accepts the pinned archive and notices

## 2. Bundled memory

- [x] 2.1 @runtime (agent) Provision Dolt 2.9.1 through bundle:prepare and prefetch on Apple Silicon and run the engine contract tests -> all nine test cases passed. Only same-host captures ran locally. The optional cross-OS capture input was absent.
- [ ] 2.2 @integration (agent) Run the archive and delivery checks against the new asset manifest -> archive fixtures and lock checks pass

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

The [release assets](https://github.com/dolthub/dolt/releases/tag/v2.9.1), [README](https://github.com/dolthub/dolt/blob/2ed0f350835d77d1091a6da1a8e03649576549d4/README.md) and [security policy](https://github.com/dolthub/dolt/blob/2ed0f350835d77d1091a6da1a8e03649576549d4/SECURITY.md) publish no separate signature or signing procedure for these archives. GitHub returned no public digest listing for any of the four release archives. The check verifies release membership, source and SHA-256. It conveys no upstream attestation.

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

# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Read a valid linked collection and an incomplete update with the previous approval -> Both CLI archive cases passed on macOS. The valid linked archive failed specifically on its hardlink count. A gzip stream missing its trailer was refused with the previous approval and no review output. The installed digest stayed intact.
- [x] 1.2 @integration (agent) Pack and read the sample manifest as a standard archive and try an extended record -> The documented command with macOS bsdtar 3.5.3 gave the same SHA-256 as the sample directory and left memory unopened. The extended-record fixture returned format guidance and its original refusal. Two parser and eleven package tests, scoped Clippy and docs checks passed.

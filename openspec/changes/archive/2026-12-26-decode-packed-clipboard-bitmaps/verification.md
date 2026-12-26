# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Decode the Windows bitmap layout on the host and inspect scaled pixels -> The original Windows transfer and the macOS codec regression both failed before the fix. Both compact V4 and V5 fixtures now scale from 4096×4 to 2048×2 with every pixel matching the known RGBA color.
- [x] 1.2 @integration (agent) Check truncated input and adjacent image cases -> All 10 host image tests passed with the file-format refusal, one-byte-short transfer checks, ordinary 40-byte headers and desktop opacity controls. The Windows platform variant runs in native CI.

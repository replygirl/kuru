# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Exercise a reasoning-only result and a draft with a blank summary -> The provider regressions and managed-memory recovery passed, including a blank summary after compaction. The reasoning-only response produced no orphan group.
- [x] 1.2 @regression (agent) Change the recipient and redact a reply alongside a broken companion -> Owner, redaction, malformed and missing-companion cases passed. Recovery restored the consulting participant's own history without copying a peer's items to the sender.
- [x] 1.3 @regression (agent) Refuse optional input or continue after tools -> All nine focused connector and four runtime cases passed, including optional refusal, ordinary and held consultation, and continuation after a tool. Clippy passed for both packages.

# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Cross-check the real mixed, abandoned and disconnected scenarios against the Windows target -> The x64 Windows test build rejected mixed, abandoned and disconnected with an OVERLAPPED Sync error through ServiceAttachment::fork. After capturing owned factories, all-feature Windows-target memory Clippy with the original BoxFuture bounds passed.
- [x] 1.2 @integration (agent) Exercise the mixed recovery flows with isolated stores -> All three affected recovery scenarios passed on macOS against real local owners, alongside two cold-starter scenarios. Ran rustfmt on the changes. Native Windows execution remains for CI.

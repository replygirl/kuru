# Verification

## 1. File and live outcomes [critical]

- [x] 1.1 @e2e (agent) Use /config set at a real terminal, then inspect the current and launch views and write again -> A real macOS PTY saved a local mode, preserved an intervening comment on a second edit, selected the provider default and wrote a different project mode. The frame named the file, overriding local source and live selection.
- [x] 1.2 @e2e (agent) Select a different choice with a file pinned and relaunch -> The mode picker warned about config.local.toml. A fresh process showed mode = ifs in the live section. The local bytes stayed unchanged after picker use.
- [x] 1.3 @integration (agent) Refuse an edit and inspect an invalid request -> A refused provider edit left the file byte-identical. The existing synchronized inspection test still read the redacted launch values after an external change. Ten CLI cases passed, including tracked and managed refusals.
- [x] 1.4 @integration (agent) Exercise live selection failure after a confirmed save -> Installing a user mode after launch and saving it gave a file receipt and a separate live failure. The file contained @workshop while the live session still showed ifs. The 13 targeted library cases, host and Windows-target Clippy, tooling and docs passed. Native Linux and Windows execution await CI.

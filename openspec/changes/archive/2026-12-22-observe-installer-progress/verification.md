# Verification

## 1. Release progress [critical]

- [x] 1.1 @regression (agent) exercise the Unix bootstrap against its isolated release transport and inspect every download -> The exact immutable-release fixture first failed on --max-time. It now checks the connect and low-speed options individually on all three captured curl argument lists.
- [x] 1.2 @integration (agent) exercise the real curl transfer settings with moving and stalled local responses -> On macOS, two local sockets using genuine curl with the shipped connect and low-speed settings transferred 1088/1088 bytes over 64 s and failed with curl 28 at 64/1088 bytes after a stall. Only the loopback transport used HTTP. The bootstrap still enforces HTTPS.
- [x] 1.3 @e2e (agent) install and reject malformed release fixtures -> All 29 macOS bootstrap cases passed, including failed producers, overflows, interrupts, invalid release content and preservation of the old executable.

## 2. Native checks

- [~] 2.1 @runtime (agent) exercise the Windows bootstrap and trusted recovery with real stock PowerShell -> defer: the supported stock Windows PowerShell bootstrap needs a native Windows host. This machine is macOS.
- [x] 2.2 @regression (agent) run shell lint, docs, formatting, strict validation and managed checks -> Actionlint, shellcheck, repository tooling, delivery Clippy, format, docs build and public links passed. Strict validation and managed-file drift are checked before commit.

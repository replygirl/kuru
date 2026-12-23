# Verification

## 1. Peer compatibility [critical]

- [x] 1.1 @integration (agent) pair an actual client with a simulated later-minor owner over a duplex byte stream -> Captured the owner’s 1.15 in a failing client frame from a 1.14 build. With the fix the client advertises its own version and returns Incompatible when the simulated owner refuses.
- [x] 1.2 @regression (agent) exercise a legacy major with a newer minor and a previous client against this endpoint -> Both legacy generation cases passed alongside the older-owner check. The client declines the incompatible descriptor before connecting.
- [x] 1.3 @e2e (agent) run the current private owner and client handshake and service lifecycle fixtures -> 10 focused memory tests passed on macOS including a live owner, an attached stream closing and starter exit. Windows execution remains in native CI.
- [x] 1.4 @regression (agent) regenerate through the guarded protocol pin test, verify without the recording setting, run lint, docs and Cospec -> The guarded recording changed only the version line to 2.1. A clean verification passed alongside host and Windows-target Clippy, formatting, docs and strict preflight.

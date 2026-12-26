# Verification

## 1. Select and submit [critical]

- [x] 1.1 @unit (agent) submit valid, malformed, quoted, withdrawn and replaced drafts -> Thirteen scoped tests passed including mixed UTF-8 code examples, nested markers, malformed and duplicate arguments, deduplication, account/idle handling, and one-use queue tickets invalidated by different sessions, edited bytes and withdrawal.
- [x] 1.2 @integration (agent) send selected arguments and cancel a parked fetch through a local fixture -> macOS managed-memory PTY and loopback HTTP fixture saw exactly the chosen argument map and URI. Esc during a third held fetch restored input without another hook, provider request or turn.
- [x] 1.3 @regression (agent) cancel a held fetch and select an unlisted resource in a real PTY -> The first version left an empty composer after both. The input that 1.2 calls restored was only the ability to type. The same PTY now shows the exact draft again each time, with no new turn, hook or provider request. A completion test also covers a selection prepared for another session and text typed while the fetch was running.

## 2. Demonstrate the terminal path [critical]

- [x] 2.1 @e2e (agent) submit a prompt and a resource from a real PTY, then paste literal examples -> The same PTY rendered the alias, redacted text and two settled turns. /retry reused the result without a new hook, MCP or provider call. A bracketed fenced paste remained literal and completed a third turn.
- [x] 2.2 @eval (agent) capture ordinary provider input containing server roles, secrets and command-like text -> macOS PTY saw both markers only under user messages and bounded public user history with untrusted alias attribution. No injected command ran and no fake secret reached a request or the screen. Host and Windows-target Clippy, locked typechecks, Rust and docs formatting, docs build, content and link checks passed. Native Windows including the new ConPTY paste case and Linux remain CI work. A broader run also reproduced an existing registry order assertion and stale terminal fixture on the combined base. The fixture passed after d359c66a and the registry correction is separate in 40d00676.

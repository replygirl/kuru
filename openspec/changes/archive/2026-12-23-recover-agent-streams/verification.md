# Verification

## 1. Contract [critical]

- [x] 1.1 @integration (agent) feed fragmented UTF-8 and multiline SSE, partial text, artifacts and terminal events alongside direct JSON and MCP streams -> The 36 selected connector tests passed with deterministic UTF-8 and CRLF fragmentation, multiline records, explicit file and data omissions, assembled artifacts, rejected late fragments and the MCP resume and silence fixtures. The synchronous case initially supplied a different history ID. The fixture now binds its exact message so foreign history remains rejected.
- [x] 1.2 @integration (agent) drop a stream before or after a task ID, change identity, withhold credentials and cancel active work -> Loopback HTTP fixtures passed with one send across early close, a single resubscription, selected task read and one complete-page lost-ack lookup. Missing or conflicting histories, tokens, identities, workspace changes and reflected credentials were rejected. A controlled clock drove one pending cancellation POST past its read silence interval, leaving delivery uncertain. Both direct and active-stream cancellation passed in the runtime.

## 2. Delivery [critical]

- [x] 2.1 @e2e (agent) run two isolated Kuru instances with a streaming part endpoint and fake successful, missing and incorrect credentials -> All 13 native server tests passed on macOS. In the authenticated two-process case the receiving part advertised streaming, the acting part received the peer answer, and ListTasks showed exactly one completed request across valid, missing and incorrect credentials. Isolated provider input, receipts, CLI output, debug ring, journal and exports contained neither fake credential.
- [x] 2.2 @regression (agent) check focused behavior, static targets, docs and strict specs -> On macOS 36 selected connector and MCP cases, 23 runtime checks and all 13 native server tests passed. Connector, runtime and application locked typechecks, host and Windows-target Clippy, formatting, docs build, links and content passed. Linux and Windows execution and combined coverage remain CI work. Only isolated local services and fake credentials were used.

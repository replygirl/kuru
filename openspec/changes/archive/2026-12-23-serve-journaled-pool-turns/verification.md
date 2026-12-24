# Verification

## 1. Access [critical]

- [x] 1.1 @integration (agent) exercise closed schemas and malformed cross-protocol names, invalid prompts, targets, unknown fields and nested approvals -> Two core and seven connector cases passed. Cross-tool arguments, extra fields, roles, empty or excessive prompts and invalid IDs are refused before the handler.
- [x] 1.2 @e2e (agent) run real clients with missing permission, ask, deny and allow plus untrusted project settings -> Real macOS stdio clients verified default and explicit ask, hidden deny, untrusted project refusal and no memory directory on refused requests. Explicit allow starts a journaled session.
- [x] 1.3 @integration (agent) check independent grants and nested tool decisions -> A stored grant required the served selector and exact authority. A real Responses fixture requested file_write during an allowed ask_pool turn. The request returned permission required and the file remained absent.

## 2. Conversation and settlement [critical]

- [x] 2.1 @e2e (agent) run ordinary turns under both protocol forms and across process boundaries -> Real clients across both protocol families continued one exact MCP ID in another process and opened a separate session on omission. A foreign, missing or held session failed. Both directed and undirected answers included the public usage and limit fields.
- [x] 2.2 @runtime (agent) cancel and disconnect during real pending work -> Both a cancellation notification with stdin open and client EOF stopped the pending hook, left an interrupted journal entry and allowed a subsequent process to reclaim the same ID. Native Windows and Linux execution awaits CI.
- [x] 2.3 @eval (agent) exercise the actual runtime with deterministic inference and private sentinels -> The fixture result contained the settled answer while excluding private deliberation, tool arguments and approval traces. Twelve selected CLI tests passed, including the six MCP server cases.
- [x] 2.4 @equivalence (agent) run CLI, connector, docs, schema and static checks -> Permission schema, untouched read-only pool, CLI help and headless tests passed. Checked mcp serve --help and the generated kuru man output. Host checks, connector, runtime and CLI Windows lint, formatting, documentation build, links and repository checks passed. Native cross-platform CI remains pending.

# Verification

## 1. Scope and transport [critical]

- [x] 1.1 @integration (agent) Run the checked permission, schema and provider offer paths -> The core schema and decision fixtures passed. Connector checks verified default ask, explicit deny, a complete long-query preview, redaction, no demo or API-key offer, changed login and context overflow before send.
- [x] 1.2 @integration (agent) Inspect ordinary and authorized stream requests on an isolated subscription issuer -> The isolated subscription fixture captured exactly three requests in the continuation test. Only the middle request had a required hosted tool, the approved public query, subscription authorization and source inclusion. The other requests supplied only a native function and preserved their opaque continuation. The search omits the unsupported ChatGPT plan field max_tool_calls.
- [x] 1.3 @integration (agent) Return successful, oversized, sensitive, refused and invalid replies -> Loopback responses kept at most eight sources and 8192 bytes with untrusted and omission markers. Secret-bearing and invalid URLs were absent. Unsupported actions, missing source proof, refusals and invented calls failed without the remote diagnostic. Multiple provider actions in one response yielded checked source URLs. The result budget kept whole addresses at the metadata floor.

## 2. Acting part and ledger [critical]

- [x] 2.1 @eval (agent) Run an authorized and a withheld search through the actor tool boundary -> The managed scripted mode sent the pre-tool rewrite to the permission channel. A deny produced one failed tool receipt and zero additional provider requests or usage entries. A subsequent false search capability removed the offer and defeated a forced proposal. The admitted call exhausted the one-tool budget before continuation.
- [x] 2.2 @runtime (agent) Observe settlement and exact retry on real memory -> On the same managed session and selected codex model, the actor ledger gained exactly one timed invocation per admitted search. The success, lost response with reported partial usage and cancelled pending call produced the expected known input totals and incomplete counts. The two completed turns replayed without additional ordinary or search sends. The provider metric recorded one failure and one cancellation.

## 3. User visibility [critical]

- [x] 3.1 @e2e (agent) Exercise an interactive search with an isolated provider and direct unattended commands -> A real macOS PTY on the isolated subscription issuer showed the query, obtained a single once answer and expanded the completed tool card with title, URL and untrusted text. Denying the next request left the hosted request count at one. Direct CLI calls exited 3 with empty stdout and query-free permission_required or permission_denied JSON. Four UI checks included checked and inert links at widths 52 and 100.

## 4. Compatibility

- [x] 4.1 @regression (agent) Verify existing native tool and provider behavior, foreground and background spec text, formatting, both lint targets, docs and repository checks -> Both focused core tests, nine connector cases, three managed runtime cases, four UI checks and the macOS PTY passed. Formatting, all-targets all-features Clippy with warnings denied for core, connectors, runtime and TUI on macOS and the Windows MSVC target, docs build and checks, repo metadata and git diff checks passed. The existing bounded-tools requirement changes only its foreground timing text. Live subscription availability was not tested because no personal account was used. Native Linux and Windows behavior and combined coverage remain CI work.

# Verification

## 1. Structure and producer limits [critical]

- [x] 1.1 @integration (agent) exercise oversized built-ins and both stdio and HTTP MCP fixtures -> On macOS the built-in table checked 256, 513 and 8,192-byte allowances. The native stdio process and loopback HTTP fixtures both preserved MCP success and application-error JSON, full markers, tail, omission count and redacted recovery data.
- [x] 1.2 @regression (agent) run producer and projection checks -> All 31 focused connector tests passed on macOS, including worst-case status fields and malformed input at the 256-byte floor. Native shell overflow accounted for exact omitted bytes. The MCP fixture accepted the exact 2 MiB wire boundary.

## 2. Delivery and recovery [critical]

- [x] 2.1 @eval (agent) have a fixture part follow file offsets through a large UTF-8 file -> The fixture part reconstructed 751 lines including UTF-8, CRLF, quotes, backslashes and a final unterminated line byte for byte.
- [x] 2.2 @integration (agent) recover the middle of a shell result after a real side effect -> The native macOS shell appended one byte once. A byte page showed the hidden sentinel with a complete redaction marker. The post hook, stored receipt, activity and transcript omitted the sentinel. Another part, a fresh session and the resumed original all received unavailable.
- [x] 2.3 @eval (agent) send a batch of large calls through a small context -> The scripted part received eight valid pages in proposal order on a single 12,000-token continuation, with a 512-token output reserve. The provider estimate accepted the actual request. A subsequent integration run exceeded the window by 23 tokens when the continuation added a compacted summary. After allowing for that summary, the regression now forces a 512-byte summary and verifies its presence alongside every receipt in the measured request. All five structured runtime and five connector checks passed locally. All 26 focused runtime checks passed on macOS, including peer consultations, recovery eviction, interrupted batches, candidate hooks and context visibility.
- [~] 2.4 @integration (agent) run the portable recovery fixtures on other supported hosts -> defer: This checkout runs macOS. The Linux and Windows legs of the pull request run the same real-memory and native shell fixtures. Workspace coverage belongs to CI.

## 3. Documentation and quality

- [x] 3.1 @regression (agent) check documentation, formatting and lints -> The docs site built and passed public content, local link and anchor checks. Formatting and both connector and runtime package lints passed on macOS.

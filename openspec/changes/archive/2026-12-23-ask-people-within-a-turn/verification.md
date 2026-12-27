# Verification

## 1. Eligibility and answer authority [critical]

- [x] 1.1 @integration (agent) Exercise native tool dispatch under default, ask, deny and absent respondent conditions -> The real ToolHost catalog and permission tests passed for default and ask with no approval sender, deny with competing allow and ask, malformed arguments and missing or disconnected respondents. The published parser/schema parity test passed.
- [x] 1.2 @integration (agent) Drive valid, rejected, delayed and lost-response cases through the request channel -> A paused-clock dispatch remained pending after 24 hours of simulated time and accepted exactly one human answer, decline or dismissal. Closed and dropped response channels yielded unavailable. Invalid answer shape and text were refused.

## 2. Durable exchange [critical]

- [x] 2.1 @integration (agent) Check the service pin and use managed memory with old and new additions -> The 2.32 protocol pin changed only the header, AddInputs and TurnAddition shapes, then passed with recording disabled. Memory tests passed byte-compatible old additions, checked new authorship and roles, explicit dismissals without synthetic user entries and malformed-record refusals. A real managed fork kept the same public node and just the separate composer correction in recall.
- [x] 2.2 @runtime (agent) Run an acting part through the normal tool loop and replay a settled turn -> Managed runtime tests passed the pre-tool question rewrite, one charged receipt, exact retry without more inference and a later pre-turn rewrite at the correct offset following an answer. The asking actor received the tool result and fork readers received the checked public roles in order. Submitting and cancelling in the same wake persisted the response once on the interrupted turn without another provider request.
- [x] 2.3 @eval (agent) Compare controlled actor requests and public replay for accepted, dismissed and unavailable questions -> The isolated loopback provider received one answered receipt, one dismissed receipt and a headless unavailable receipt in their corresponding turns. The reopened public history showed the original part attribution and response text without the deliberation sentinel. Retrying the headless turn repeated no provider request. A denied direct command exited 3 with a typed refusal and empty stdout.

## 3. Interactive result [critical]

- [x] 3.1 @e2e (agent) Inspect native PTY frames for an answer, dismissal, interrupt and reopened session -> On macOS the real terminal displayed the question, public destination, actor and controls in completed frames. F9 sent the typed answer, Esc recorded dismissal, reopening displayed both exchanges and Ctrl+C interrupted the next question. The existing private MCP form and headless cancellation fixture passed separately. Native Linux and Windows terminal runs remain CI checks.

## 4. Compatibility

- [x] 4.1 @regression (agent) Run focused tests, schema, formatting, host and Windows lint, docs, repository and CoSpec checks -> The focused connector, API, schema, managed memory, runtime, macOS terminal and real headless cases passed. Formatting, all-target Clippy with all features for all five affected crates on macOS and the Windows target, the public docs build and link checks, repository metadata and strict change validation passed. Native Windows and Linux execution and workspace coverage remain CI checks. No live account was used.

## Integration checks on 2026-12-26

The real terminal question, dismissal, interruption and headless retry case passed on macOS. The runtime checks also covered attended retry on a non-UUID turn, racing stop, fork and waiting draft ownership.

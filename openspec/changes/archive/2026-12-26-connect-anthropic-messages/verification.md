# Verification

## 1. Authorized route [critical]

- [x] 1.1 @e2e (agent) Invoke the executable with built-in and named Messages fixtures, distinct keys, automatic and remembered choices, workspace claims, auth and doctor -> The executable used two loopback destinations with different fake headers. Workspace refusal, key status, offline doctor, automatic model refusal before network, saved selection, explicit selection, and usage recorded in each session passed. Nine provider integration cases and one cost projection passed.
- [x] 1.2 @regression (agent) Exercise the schema, existing OpenAI tests, missing key, child environment and rejected configuration -> The route and schema checks passed including protocol conflicts, credential references, no top-level inheritance and an unused endpoint. The Unix child process checked both API variables were absent. Existing Chat tests passed. The Windows child check awaits CI.

## 2. Native inference [critical]

- [x] 2.1 @integration (agent) Stream text, a private summary, two fragmented calls and their results and activate instructions in a tool round -> Captured two fragmented calls and a single ordered result message. The private signature never entered observed events or a different actor's request. Changed instructions and tool removal discarded thinking and preserved the exchange. Cancellation during partial arguments left no continuable request.
- [x] 2.2 @integration (agent) Compare captured requests across parts, changed tools and eligible and incompatible schemas -> Fixtures compared the two actors' cache boundary, separate messages, wire schema subset and ordinary tool fallback. The CLI sent the expected version and distinct key only to each selected address.
- [x] 2.3 @integration (agent) Inject auth failures, invalid input, throttling, overload, refusal, truncation and stream interruption -> The final connector selection passed 22 checks including overload and throttling, a server retry veto, spending and authentication errors, malformed or interrupted events, refusal and truncation. Remote error text stayed private. A fragmented response with more than two MiB of envelopes retained the whole bounded answer.

## 3. Usage and discovery [critical]

- [x] 3.1 @integration (agent) List new models and measure prefixes without dispatch -> Paginated loopback discovery kept opaque identifiers, capabilities and effort names, rejected repeated cursors, and preserved the endpoint query. Growing prefix estimates increased without contacting the service.
- [x] 3.2 @integration (agent) Round-trip cumulative counts and historical rows through the ledger and cost view -> Five ledger, reducer and protocol pin checks passed. The real CLI fixture recorded nine uncached, one read and two write tokens as twelve inputs per invocation. The cost projection exposed unpriced terms and incomplete aggregates. Host all-target Clippy, formatting and documentation checks passed.
- [~] 3.3 @runtime (agent) Run the ignored Messages exercise only with an expressly supplied key -> defer: The ignored live_messages_smoke requires an explicitly supplied key and model and may incur a charge. Only synthetic keys and local HTTP peers were used in these checks.

# Design

## Context

Each configured connection already owns authorization for a single key and an adapter-specific request projection. Each actor retains live tool inputs behind that adapter. Existing operation budgets distinguish a definitive HTTP rejection from unknown dispatch and accepted streams. Settlement records already encode a bounded list of provider timings.

## Goals / Non-Goals

Keep ordinary single-key and subscription paths free of an extra dispatch layer. Scope the additional credential choice to an explicitly configured API connection. Leave provider chains, part assignments, live credentials and subscription login policy outside this change.

## Decisions

- Add an exclusive ordered list on the provider section. An independent first key plus extra reserve list would permit a layered reserve to take effect under a different primary. Keep the first name visible to existing local readiness checks. Preserve the old digest for connections without a list.
- Construct a small set of adapters for a pool through the same route factory. Each resolves its own environment name when selected. Replacing an Authorization header on a built body could transfer native items for a different recipient or require the wrapper to understand every adapter's headers. Keep per-key retry logic inside the existing transport and accept only typed exhausted rejections.
- Retain at most three keys and nine provider sends across the request. Preserve the worker's independent attempt ceiling. A live result returning to a tool issuer can retry that same credential but cannot switch. Keep actor state scoped to the session and turn, release it with a worker and route local estimates to the same adapter as dispatch.
- Extend the existing timed attempt representation to support a duration and a closed result code together. Keeping old durations in their original JSON format preserves receipts. A second parallel list would need independent length and alignment validation. Fold by configured provider on detailed reads so routine status reads stay unchanged.
- Verify the protocol pin on an actual attached service. An in-memory counter alone cannot prove attribution after reopening or distinguish two settlement proofs.

## Risks / Trade-offs

- [Protect private state] → Keep key values inside the concrete connector. Reject enrollment of a login, withhold later keys until an eligible response, and exercise sentinel failures.
- [Bigger records] → Preserve the existing maximum attempt count and avoid storing repeated names inside each attempt.
- [Extra adapters] → Allocate the wrapper only for declared pools, using the same limit as the retry envelope. All actors using the connection share the adapters.
- [Timing or drop races] → Use deterministic loopback peers with exact dispatch counts, interrupted waits and incomplete responses. Scope all waits to actual transport progress.

## Integration contract

The resolved connection holds the ordered environment names. The provider factory receives only the selected section. A connector chooses the next credential from an explicit rejection type, never from response prose. API-key adapters continue to build their own headers and requests. The runtime sees fixed attempt results and elapsed times. The private service accepts the extended settlement evidence at protocol 2.42. Existing single-key evidence and unobserved historical outcomes stay readable. No new SQL table or public transport contract is required.

## Operational surface

The native terminal uses the existing `/cost` action in the same process on all supported systems. Credentials come from the selected environment names in the current invocation. No listener, background owner, server installation, sidecar, container, SDK or additional account is needed. Only the approved endpoint receives requests, with the bounded single-credential retries inside the shared nine-send envelope. Integration fixtures use disposable localhost ports, temporary storage and synthetic keys. The private session service retains native access control and exact client compatibility.

# Design

## Context

Kuru dispatches one checked native function at a time after its hooks and permissions. The subscription connector owns the endpoint, session credentials, attempt loop, event framing and private actor continuation. A hosted search on an ordinary completion could run before any Kuru tool authorization.

## Goals / Non-Goals

Keep search optional at the provider boundary and reuse the native tool, usage and transport contracts. Keep ordinary completion payloads, actor histories and fetch policy independent. No new persistent grant, model request flag, first-use download or live login test.

## Decisions

- Let the provider describe a search destination for the selected model. Pin that offer to the active actor batch. A provider label alone would continue to authorize an operation across a destination change.
- Construct an authorized query in the connector after the tool host checks the effective arguments. Dispatch on the same subscription session with its origin and credentials checked again. Reusing the actor completion would expose private context and risk replacing pending invocation evidence.
- Use a separate invocation identity under the originating operation, model and part. Folding a second provider dispatch into the first would lose attempts, reported usage or a failed outcome.
- Accept reconciled terminal search evidence and publish bounded HTTP(S) sources as untrusted data. A free-form provider answer without evidence could masquerade as search. Never follow a returned URL automatically.
- Reuse the current tool card and transcript link handling. A new results panel would unnecessarily duplicate terminal input and scroll logic.

## Risks / Trade-offs

- [Subscription backend compatibility] → Fail closed on refusals, unknown output or missing search proof, with no fallback to an API-key route. Use the official [Responses search contract](https://developers.openai.com/api/docs/guides/tools-web-search?api-mode=responses) and isolated HTTP fixtures. No assertion of live account availability.
- [Hosted actions] → Keep one permission and one ledger invocation per Kuru search. The provider may expand the query, search again or read pages internally. Omit `max_tool_calls` because the [ChatGPT plan preview](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) excludes it. That preview describes a separate public API flow and does not establish exact compatibility with Kuru's subscription endpoint.
- [An account changes while a prompt waits] → Check the pinned provider route and destination through the network call.
- [A server returns errors, sensitive URLs or unbounded data] → Keep response and result budgets, validate addresses and use Kuru-authored diagnostics and ordinary secret projection.
- [Cancellation overlaps usage settlement] → Retain ledger ownership through the final observation and cancellation result.

## Operational surface

Only the established subscription transport sends the query. The recipient may use online search services to answer it. No configured MCP headers, URL fetch, process actions, alternate providers, new services or independent credentials.

## Integration contract

One authorized native call sends a single-purpose stream request requiring hosted search, without the part's tools or prior messages. A completed search supplies bounded source records, while refusal or stalled framing yields a checked failure. Durable usage admission precedes network dispatch and the tool result follows normal operator, hook and turn boundaries. Fixtures inspect both ordinary and search requests and a managed usage ledger.

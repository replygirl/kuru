# Design

## Context

The same Responses projection estimates context and prepares the submitted body. Native tool definitions share the neutral catalog with namespaced MCP tools. The host and permission layer use omission to select defaults. A pre-tool hook can replace arguments.

## Goals / Non-Goals

Keep the emitted schema, runtime values and permission checks aligned. Preserve the original declaration and the provider's raw prior output for continuation. Leave final answer schemas and additional providers to their own changes.

## Decisions

- Check the documented Responses subset locally in the projection. A server rejection can consume a request, so never discover strictness by sending a second request with weaker constraints.
- Only project native top-level optional fields whose non-null type can retain exactly its prior meaning. Treat their null values as absent in the effective call, including hook rewrite validation. Globally dropping nulls would change MCP input and arbitrary nested data.
- Keep functions with unsupported or ambiguous schemas non-strict. An automatic schema repair for third-party tools could silently change their contract. Bound shape inspection and preserve deterministic ordering.

## Integration contract

Use the [Responses structured output subset](https://developers.openai.com/api/docs/guides/structured-outputs) and [strict function calling](https://developers.openai.com/api/docs/guides/function-calling). Test the same API-key and subscription request builders with synthetic credentials and local transport fixtures. The connector owns POST /responses, the string call ID and function name. Bind normalization to the original declaration with that name. Keep raw continuation output and transport authorization intact.

## Agent behavior

Inspect captured tool definitions, the completed call seen by permissions and hooks, and actual checked tool results. Include optional paths and refusals. Tools outside a phase remain unavailable.

## Risks / Trade-offs

A provider may implement less than the published subset. Fail closed on unsupported shapes, keep the original schema and propagate route rejections. Bound nesting and counts and avoid remote reference evaluation. Preserve concrete values even when false, zero or empty.

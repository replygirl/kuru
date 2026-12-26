# Design

## Context

Kuru measures input offline, arms the selected provider after trust and journals normalized output. Messages has distinct tools, private thinking and usage fields. The connector owns the wire format and transient state.

## Goals / Non-Goals

**Goals** are correct tool continuation, a bounded stream and attribution to the actual service.

**Non-Goals** include subscription login, fallback, image transfer and persistent signed reasoning on this route.

## Decisions

1. Resolve the effective route once and share the transport. A client per model would duplicate connections and risk changing recipients during a turn.
2. Reuse the bounded request, attempt and SSE primitives. A general SDK would add another replay policy and remote error formatting. Follow the [versioned Messages API](https://platform.claude.com/docs/en/api/versioning), [stream events](https://platform.claude.com/docs/en/build-with-claude/streaming) and [error contract](https://platform.claude.com/docs/en/api/errors).
3. Hold original ordered assistant blocks for the matching tool continuation. Reconstructing a signature or replaying a subset can invalidate the request. Match the actor, route, model, tool call lineage and context first. Keep summaries on the private event path. See [thinking and tools](https://platform.claude.com/docs/en/build-with-claude/thinking/reference/tool-use).
4. Mark the shared instruction boundary as well as the growing conversation. A single end marker can miss a shared prefix across parts. Limit strictness to compatible tools using the [schema rules](https://platform.claude.com/docs/en/build-with-claude/structured-outputs/schema-rules).
5. Extend optional usage with a cache write count. Folding writes into ordinary price estimates would invent a rate. Preserve old records and check the private protocol with the accounting fixtures.

## Risks / Trade-offs

- Partial output could trigger a malformed call. Validate all calls before completion and prevent retries after stream admission.
- Continuation can outlast an actor. Bound bytes and entries and discard unmatched or released worker state.
- Private deployments may omit model metadata. Retain unknown identifiers and use conservative local estimates.

## Operational surface

All supported native executables select the protocol through configuration before model listing or inference. No listener or daemon starts. The reviewed environment variable supplies the only key, with `ANTHROPIC_API_KEY` as the built-in default. The contributor suite uses loopback fixtures with synthetic keys. Existing dispatch, retry, payload, progress and context limits apply.

## Integration contract

The connector calls `GET /v1/models` and `POST /v1/messages` on the built-in service, or the corresponding paths under an explicitly reviewed API base. Model and tool IDs remain opaque strings. Fixtures check `anthropic-version`, `x-api-key`, paginated catalog JSON, ordered content blocks, cumulative usage and terminal SSE events. Raw signatures never become Kuru event IDs or fields on public messages.

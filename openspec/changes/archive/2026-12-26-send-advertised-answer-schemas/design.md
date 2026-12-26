# Design

## Context

The runtime already supplies an optional answer schema on requests that can settle the turn. Each adapter measures the serialized payload and keeps a model catalog within its selected connection. Messages also binds the prepared envelope to the live tool round.

## Goals / Non-Goals

Keep the existing CLI, provider protocol selection, retry policy and local validator. This change adds no endpoint, model inference rule, schema transformation or persisted format.

## Decisions

1. Keep a small set of advertised flags by exact ID inside each existing route cache. The credential pool can share these facts while signed continuations remain private. Inferring response support from strict tool support alone would send unsupported fields to compatible servers.
2. Reuse the Messages flat-object check and the Chat route's existing strict eligibility check on the original value. Rewriting a caller's constraints to fit a provider could disagree with the local validator.
3. Follow [Messages structured outputs](https://platform.claude.com/docs/en/build-with-claude/structured-outputs) with its [schema rules](https://platform.claude.com/docs/en/build-with-claude/structured-outputs/schema-rules) and [Chat structured outputs](https://developers.openai.com/api/docs/guides/structured-outputs). Add the native field to the measured request, since a separate step after measurement could exceed budget and invalidate continuation checks.

## Risks / Trade-offs

An incompatible or stale advertisement can lead to rejection. Treat it as an ordinary provider failure. For requests without positive evidence, the existing schema instruction and local checks still work. A caller-supplied schema goes to the answering endpoint, whose own schema retention rules apply.

## Operational surface

The installed CLI uses the chosen connection and its ordinary key, request bounds and selected model. There is no new listener or deployment dependency. Tests bind isolated loopback ports with synthetic keys.

## Integration contract

The connector reads exact model IDs and advertised facts from the current catalog. It sends unchanged schema values to the selected Messages or Chat Completions endpoint with its existing authentication. A mock HTTP server records both discovery and generation, and the local validator independently checks the resulting text.

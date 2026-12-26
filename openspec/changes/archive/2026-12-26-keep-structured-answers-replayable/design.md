# Design

## Context

A local retry is tied to an admitted journal. A schema-checked turn also binds the digest of the selected schema. The stored last-submission pointer drops that binding. Separately, speaker corrections rely on ordinary conversation history which a mode can withhold, and native strict validation admits constructs outside the provider subset.

## Decisions

Store only the digest needed to match a local retry and replay a completed outcome. Keep the executable schema with the initiating request and refuse a new checked dispatch without it. Preserve the previous dispatch uncertainty checks. Keep current-round evidence for a history-free speaking correction, with no repeated effect or new tool access. Drop that evidence on speaker change. Limit native strict declarations to the supported subset and use local validation for all final answers.

## Risks / Trade-offs

Current inputs and receipts can be large. Reuse the configured request window and give no other actor access to the correction. Never promote receipt data to instructions or resubmit old tool calls. Existing ordinary and image-only retries retain their identity. A strict fallback can lead to a correction round, still under the existing turn budget.

## Operational surface

The normal local runtime and terminal retain session ownership. Tests use an isolated project, synthetic schemas and a fake or loopback provider. No new user credentials or services.

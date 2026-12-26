# Design

## Context

Layered TOML, command overrides, checked review and project preferences converge in ConfigSnapshot. Memory bootstrap and narrow account operations can consume configuration before ordinary finalization. Some service errors are local to an alias.

## Goals / Non-Goals

**Goals** are deterministic source-aware substitution, no repository reads during review, scoped errors, and parity between schema and native consumers.

**Non-Goals** include shell interpretation, substitutions in prompt text, provider configuration redesign and configuration writes.

## Decisions

- Inventory reference syntax and credential names from written layers. Resolve effective values through one core implementation with an injectable lookup. Expanding entire TOML strings before parsing would allow data to change the shape of a field or require values for overridden leaves.
- Use an explicit allowlist. Reject repository target substitution. A language server requires review even when it comes from a personal file. A claim may also include both personal and project fields. Bind the caller's chosen targets to the written claims in a separate step after parsing. Only their digests and names participate in review, and all consumers share the captured selection. Credential fields and repository model choices retain their separate rules.
- Bind permitted repository references through manifest claims. Keep the source projection separate from effective configuration. Redacting after rendering could retain a value in a durable receipt.
- Reapply semantic validation and policy to the activated configuration. Preserve narrow bootstrap uses and isolate missing alias settings. A process-wide eager expansion would make unrelated credentials and servers dependencies of inspection.

## Risks / Trade-offs

- Shell interpolation can already be literal child input. Document the opening escape and require a new review or explicit refusal for older project references.
- Error chains and caches can include endpoint or command data. Exercise real consumer paths with sentinel values and keep the written form wherever a value may be displayed.

## Operational surface

Kuru expands values in the native process that owns the invocation. No new service, bind address, port, binary, secret, or background worker is required. Every supported platform uses the same source rules. Existing connection, process, file and protocol limits apply after expansion.

## Integration contract

The written configuration remains the input for JSON Schema and trust review. Core decides field eligibility and validates the expanded value with the original type. Hook and MCP launchers receive ordinary argument vectors, agent and provider clients receive checked settings, and the memory owner receives the selected path. Isolated child fixtures use literal sentinel data and local request records. Credential retrieval stays at the authorized connector.

# Design

## Context

The existing connector binds MCP credentials to an account digest and a checked manifest. Mutation prepares the new generation, validates every chunk, commits one replacement and only then retires the older material. Losing a reply to any of those steps must remain recoverable. The sign-in store uses a separate namespace, account derivation and size bound.

## Goals / Non-Goals

- Keep the native storage implementation inside `kuru-platform`. Preserve all MCP addresses, accepted record sizes and serialized bytes.
- Reuse interrupted publication and reconciliation inside the connector. Exercise oversized valid credentials, corrupt chunks and isolated generation cleanup before integrating account selection.
- Preserve the existing sign-in flow and file format in this stage. Account migration, status wording and user documentation follow in the activation change.

## Decisions

- Keep typed platform failures small and free of backend payloads. Quoting backend errors can disclose account or secret values. Only a host with no credential facility can qualify for the first-use private-file policy. A temporary refusal never proves the facility is absent.
- Share only record framing, bounded chunk operations and manifest recovery. Each credential family owns the validation and encoding of its logical value. A record for another family must fail validation even when native fields are copied.
- Keep mutations under the existing caller lease across every native item. A second lock scheme could order overlapping refresh and logout operations differently. A read-only status check may report an unfinished transition without repairing it.
- Retain the generation schema and index width. A new manifest version would require migrating all existing MCP entries without adding useful capacity. Use explicit family limits and a maximum-length valid subscription sign-in test to guard the capacity choice.

## Risks / Trade-offs

- Native services report different errors and some attempt desktop prompts. Reject known locked and denied states before making network requests. Treat unknown native failures as unavailable and keep failure diagnostics independent of the supplied secret and the OS message.
- On macOS the safe Security framework wrapper can disable interaction for the duration of a credential operation. Restore the caller's previous setting and serialize against other Kuru keychain calls because that switch is process-wide. A successful lookup of the login keychain is separate from permission to use a given item.
- Linux keyring's high-level item search and creation can execute unlock prompts after a lock-state check. Use only Secret Service's encrypted get and set operations for credential bytes. Issue non-replacing creation with a fixed public reservation specific to this account, and deletion directly through D-Bus. Refuse all returned prompts without ever calling Unlock or Prompt. Check the exact address, match count and original generation again before a mutation. A matching unpublished reservation can complete a new creation, while an established sign-in always requires its complete native payload. Share the pinned keyring's secret-service 5.2.0 and zbus 5.19.0 APIs to avoid a second D-Bus runtime.
- On Windows use the native credential manager and treat loss of the user's logon session as locked.
- Shared framing changes can disrupt MCP on upgrade. Pin the previous logical and native encodings and verify all existing failure-recovery tests.

## Migration Plan

No migration or new file writes here. A follow-up activates the new family and handles legacy migration under the existing authentication lease. The previous MCP implementation remains able to reopen its records.

## Integration contract

`kuru-platform` owns fixed service names, opaque account addresses, OS capability and generation-checked native item access. `kuru-connectors` owns logical records, their size limits and their generation manifests. An MCP account continues to derive its address from the checked project and alias. The subscription adapter will supply its own account digest under its authentication lease, with no caller-selected service, path or network endpoint in the native protocol.

Native checks use random identities in a fixed test-only subscription service. Only a separate fixture constructor selects that service. Shipped builds enable the platform's `test-support` feature through the delivery package, so the feature must not change the production service. The synthetic store fixtures exercise refusal, generation races and interruption without accessing an operating system account. Manifest decoding checks the family, current framing version, digest, length and chunk count. There is no new public API route, RPC or SQL schema.

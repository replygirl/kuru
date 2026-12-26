# Design

## Context

Native credentials already have checked create and exact readback, while lifecycle locks protect retained directories across processes. Existing keyring consumers have fixed MCP addresses.

## Goals / Non-Goals

Use these primitives to prepare key ownership. Storage integration, database migration and the terminal prompt follow after this boundary is verified. Keep the unconnected owner implementation test-built until then.

## Decisions

- Choose a fixed memory service and a distinct envelope. A caller-supplied service string would also permit unrelated lookups.
- Name the native entry with a domain-separated digest of a random 32-byte key. Path-based addressing would prevent recovery from a moved store. Only a public identity and pending or acknowledged state belong in the checked marker.
- Serialize admission under a directory lock. Verify native readback, persist a pending identity before presentation, then check the retained directory, marker and key again before acknowledgement. Presenting after publication would permit another seal to race the user's handoff.
- Resolve an existing identity independently of admission. Dedicated recovery avoids writing any foreign key into a new directory. Keep transient key buffers in wiping wrappers and formatting redacted.

## Risks / Trade-offs

- A stop between native creation and pending marker publication may leave an unused native item. No store has used it and Kuru never enumerates or removes uncertain records.
- A blocked prompt holds the local admission lock. Bound contention separately and keep ordinary opens and existing recovery independent of the lock.
- A compromised owner can read live plaintext. This feature applies to copies at rest and makes no secure deletion promise.

## Integration contract

`kuru-platform` owns exact `keyring::Entry` creation, bounded native bytes and generation checks. Memory supplies a 32-byte opaque digest, verifies that the returned key reproduces it and maps platform failure kinds to recovery guidance. The synthetic backend exercises the same record interface and injects failed or mismatched reads. Native tests stay in CI. No provider credentials, user-controlled service names, database schema or wire changes enter this boundary.

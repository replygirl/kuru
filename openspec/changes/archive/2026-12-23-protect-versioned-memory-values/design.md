# Design

## Context

A sealed store keeps the existing managed engine. Its connection pool already identifies the selected live, candidate, ledger or historical view. A restore may change the external identity while keeping its original SQL provenance. Legacy SQLite input, requested plaintext exports and OS or application credentials have separate owners.

## Goals / Non-Goals

Protect values before the first engine write, including derived records and temporary verification images. Leave identifiers, kinds, times and sizes queryable. This stage supplies storage mechanics. The user command, its handoff and conversion of existing stores follow separately. No host keychain access is required by plaintext operations.

## Decisions

- Use the maintained RustCrypto XChaCha20Poly1305 implementation with an independent random extended nonce per field, a versioned envelope and associated data bound to the field and its logical address. Reusing a project-wide nonce counter across concurrent branches or restored machines would require another durable serialization mechanism.
- Wrap a random per-store key under the directory key. Bind the descriptor to the original SQL identity so a checked remap preserves the image. Keep the descriptor in the existing private identity and backup manifest. A separate sidecar would introduce a second publication boundary.
- A sealed origin has a random UUID using the custom version field, where ordinary origins have always used version 4. The discriminator survives a physical remap in the original SQL identity. Reject a missing or unexpected descriptor on that identity, then separately authenticate the wrapped keys and check the actual SQL origin. This detects a stripped manifest even when someone also changes its format number. A UUID never authorizes access.
- Carry an immutable value codec through the existing owner and pools. Explicit field access avoids implicit task state escaping a spawned write or confusing simultaneous projects. Keep plaintext strings borrowed on writes and avoid keychain checks for plain identities.
- Account for framing at bounded SQL reads and enforce the original logical limits after opening. Human and actor search keep their existing predicates, privacy selection and pinned cuts. Do not give SQL a text index or a plaintext key.
- Widen bounded physical columns only where the authenticated representation no longer fits. A lower logical limit would strand accepted project data. Session labels widen under schema 15. A fixed-width operation request digest is an equality witness only. Protect it with HMAC-SHA-256 under an independent random key wrapped with the store key, retaining receipt comparison across uncertain replies and preserving old receipt column types.

Plain labels already accepted up to 1,024 UTF-8 bytes, while a framed label can exceed 1,024 characters. For older sealed catalogs produced during import, the existing nullable legacy-prefix field carries only the encrypted overflow and an optional encrypted prefix under a separate field tag. No valid plain encoding is reinterpreted. Version 15 reunites and authenticates the old pieces in bounded pages and keeps one widened label representation. A multibyte final character exercises the old logical limit.

## Integration contract

The native secret boundary provides one immutable directory key per checked identity. The engine receives ordinary bounded strings and preserves existing native refs. New metadata is versioned and checked before use. Restore and independent verification use the same authenticated path. The synthetic test provider uses isolated records and existing directory checks.

## Risks / Trade-offs

- Ciphertext is larger. Account for exact encoded lengths, enforce plaintext limits and test boundary-sized records.
- A missing or corrupt key must never initialize an empty store. Verify the descriptor before engine writes and distinguish native refusal from a damaged encrypted value.
- Encryption at rest cannot contain processes acting as the same user or securely erase earlier plaintext copies.

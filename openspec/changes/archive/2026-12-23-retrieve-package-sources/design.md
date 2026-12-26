# Design

## Context

The installer needs a stable description of a source and an unmodified body for archive verification. The existing transport already pins a fresh public resolution for each request and supplies no proxy or credentials.

## Goals / Non-Goals

**Goals:** Limit network authority to one explicit archive, bound bytes and preserve the selected commit so consumers can compare it with the archive.

**Non-Goals:** Git clients, private repositories, credentials, mirrors, redirect discovery, extracting files, approving a package or interpreting model requests.

## Decisions

- Use a parsed immutable source. An explicit GitHub coordinate maps to the public archive host with a full 40-digit hexadecimal commit. This avoids moving refs, remote Git execution and an extra API exchange.
- Accept only direct HTTPS URLs without credentials, query parameters or fragments. Saved sources remain fit for inspection. Authors can supply the final public URL when a site normally redirects.
- Reuse the public connection and stream reader with a byte budget. Text projection continues only in the tool. A whole-operation deadline would interrupt ongoing progress, so only inactive reads expire.

## Integration contract

Only a caller holding a validated source can request a download. A successful response supplies the original bounded bytes and the optional expected commit stays available to the caller. The consumer checks archive structure and revision before offering review. No receipt, permission or project approval is created.

## Risks / Trade-offs

- A response can lie about size. Check the declared length and every streamed chunk.
- Hosts may return redirects, errors or partial bodies. Accept only status 200 with identity encoding, return fixed errors, and leave offline directory or file installation available.
- Source archive compression can change over time. Review belongs to the selected package content after decoding.

# Proposal

## Why

Installing a package by address needs its original compressed bytes. A provider connection carries unrelated credentials and the existing web tool intentionally rewrites, redacts and shortens text. Package review needs a bounded transfer with neither effect.

## What Changes

- Accept a direct public HTTPS archive or a public GitHub repository pinned to a full commit object ID.
- Share the web transport's checked name resolution, pinned connection and inactivity limits. Reject redirects, embedded credentials, partial replies, non-identity encodings and oversized inputs before returning bytes.
- Test the binary transport with local HTTP fixtures while keeping the public entry HTTPS-only.

## Capabilities

### New Capabilities

- `package-sources` — retrieve an explicitly requested package source before decoding and review.

## Impact

The connector crate gains a package source parser and a bounded download operation. The web tool keeps its permissions, redirect policy, redaction and projection. This change has no automatic fetch, installation or activation path.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — public HTTPS archive transport
- [ ] agent-behavior

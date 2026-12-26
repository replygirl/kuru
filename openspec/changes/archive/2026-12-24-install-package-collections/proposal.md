# Proposal

## Why

People should be able to share one or several packages without requiring Git, another language toolchain or an installer script. Every source must still produce a single exact document for review.

## What Changes

- Accept a directory, a gzip-compressed tar file, a direct public HTTPS archive or a GitHub repository pinned by full commit ID.
- Support a small collection index and explicit selection of one named member. Updating a package keeps the same identity and repeats review.
- Use the existing bounded archive reader and public-source connector before the existing approval and private publication path.
- Document packaging and exercise equivalent content, ambiguity and tampering.

## Capabilities

### Modified Capabilities

- `extension-packages` — explicit archive and collection source selection.

## Impact

Core collection validation, application package commands and tests, package author guide and the application dependency on kuru-archive. No automatic discovery or downloads during ordinary configuration capture.

## Surfaces

- [x] interactive — source review and member selection in the CLI
- [ ] deploy
- [x] integration — public HTTPS and pinned GitHub archives
- [ ] agent-behavior

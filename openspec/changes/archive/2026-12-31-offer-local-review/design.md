# Design

## Context

The existing panel and plain commands share a review session. The connector already owns model integrity, transfer, storage and eviction. The terminal owns the conversation lifetime and the private data directory.

## Goals / Non-Goals

Allow one installation to serve several projects without letting one project select another's reviewer. Keep credential handling, inference policy and distribution validation in the connector. No background service or startup network probe.

## Decisions

- Keep the offer revision in private user state alongside the shared model. A per-checkout marker would repeatedly invite the same person in every repository.
- Show a quiet invitation and require a separate explicit download. An automatic fetch would spend bandwidth without consent.
- Select Local on confirmation and explain that review may need a human until ready. Applying the choice in a later callback could overwrite a more recent change or allow an unexpected remote review in the meantime.
- Give the interactive session one owned transfer and coalesce progress. Updating the view on every network packet would compete with typing. Keep immutable snapshots free of transfer ownership.

## Operational surface

The existing permission panel and plain command open the same controls. Display the provider of the assets and expected size before installation. Offer retry, cancel, source selection and removal with shared scope visible. No model input or provider key is part of a download request.

## Integration contract

The connector owns the exact Hugging Face HTTPS model and tokenizer revisions, download lengths, allowed CDN redirects and SHA-256 digests. The terminal stores only the opaque revision marker, offers the connector's expected byte total, and receives cumulative bytes through the installation callback. It never supplies a URL or a file from the project. Local inference receives the same typed evidence as every other reviewer. The accepted end-to-end fixture uses these two pinned assets and a simulated actor.

## Risks / Trade-offs

- Another session removes the shared file → the selected reviewer checks the asset before reuse and after scoring. Missing data asks the user.
- A crash interrupts the transfer → the connector keeps publication atomic and cleans stale partial data under its next exclusive mutation.
- A small viewport hides the warning → require full disclosure or the plain equivalent before accepting confirmation.

# Design

## Context

Chat Completions and Responses now share a sender. The shared request deadline covers a catalog or a stream starting up. Speech dispatch must reset its silence deadline as the transport consumes each chunk, including on a replay. A generic request future loses that evidence.

## Decisions

Use the subscription identity held by the current send policy for each upload. Require a subscription before turning a replayable template into the current attempt’s stream. Preserve the existing request budget, login validation, retry reporting and separate response deadlines. A configured provider with an API key has no subscription.

## Integration contract

The subscription owns transcription and the selected login. The sender owns timing, credential rotation and accounting. In-process HTTP fixtures supply a fake subscription and deterministic recordings. Keep the CLI, configuration paths, wire types and model choices unchanged.

## Risks / Trade-offs

Moving the upload onto the shared stack can increase ordinary futures. Box only the upload. Exercise stalled and replayed attempts, login changes, ordinary inference, configured provider selection and masked configuration edits.

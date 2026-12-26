# Design

## Context

Dictation has no inference observer. It therefore skipped the observer's final identity check and reused cached credentials after status-based backoff. The catalog startup timer also covered connection, upload and service-side transcription as one interval. A valid multiline reply reached a validator designed for a single line.

## Decisions

Use the private credential snapshot check for every dictation dispatch, while preserving the existing post-response check. Keep one replayable multipart template per recording. Stream bounded pieces of an attempt through the configured HTTP client, preserving Content-Length and recording only the latest time at which the transport accepted a piece. Observe this time when the provider startup silence window expires. Keep the separate response-body reader unchanged.

Normalize CRLF, CR, LF and tab in hosted text before single-line checks. Keep the original bound, speech-rate check and plain draft path. Decline other controls before trimming so leading and trailing controls cannot hide in whitespace.

## Integration contract

The request keeps its route, account and WAV framing across retries. A changed session is distinct from a credential refresh for the same session. Tests use isolated account fixtures and a loopback HTTP endpoint, synthetic samples, controlled time and observable request counts. Returning text never submits a turn.

## Risks / Trade-offs

Body consumption is the transport's progress signal. It does not prove remote processing or acknowledgement. Buffered data can run ahead of the network, but only up to the input bound. Silence still ends the operation and cancellation drops the active request. As with other provider operations a credential change after dispatch cannot recall data already handed to the transport.

## Operational surface

The existing native application opens no new listener. An active user-selected subscription remains required. Operation budgets and the 8 MiB recording and 64 KiB response bounds stay unchanged. Local tests use isolated fake accounts on an ephemeral loopback port on the host. No real device, public endpoint, container or extra secret is needed.

# Design

## Context

The runtime always installs a review channel on the driven session. A tool-only SDK client cannot receive instruction reviews on that channel, so a nested manifest requiring trust is refused even after launch approval. The CLI and SDK also diverge in two startup diagnostics.

## Decisions

Use the existing review evaluator and its complete encoded question limit of 64 KiB. Add independent opt-in for instructions, a private host event and a one-use answer method. Keep the existing tool answer and cancellation paths. Share startup notices at project selection and configuration resolution before the affected work begins.

## Risks / Trade-offs

A large manifest can exceed the offer limit. The evaluator then withholds the offer and refuses the request. A host must render the full manifest as untrusted text and keep decisions under human control. Do not relay private approval data to the turn stream.

## Integration contract

Existing hosts retain their current review settings. Both tool and instruction offers use live UUIDs and report withdrawal on the existing private close event. Only the originating review accepts its own kind of reply. The SDK never exposes persistent approval. The sample uses the same data directory for provider login, account review and the conversation.

## Operational surface

The existing sample uses the native host binary, a local terminal input stream and the same bounded one-client driver. It opens no new port or external channel. Tests use isolated directories, a loopback provider and synthetic account values. Native packaging, supported architectures and credential handling stay unchanged.

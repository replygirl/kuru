# Verification

## 1. Lifecycle [critical]

- [x] 1.1 @e2e (agent) drive a real host through create, list, rename, resume, remove, restore, fork and close with isolated stores -> The native catalog fixture created, renamed, removed, restored, resumed and forked a saved answer, closed the host and reopened it. A real 33-session catalog paged in two calls and rejected a stale cursor.
- [x] 1.2 @integration (agent) inspect each generation, try stale and current endpoints and reconnect another surface -> The original client saw a fresh generation, ID, queue and answer after create and resume. The retired relay failed and a current attachment saw the exact new snapshot.
- [x] 1.3 @regression (agent) attempt missing, active, attached, busy and unauthorized operations -> The two native catalog cases exercised invalid arguments, missing and active records, an attached writer, delegated access and a blocked turn. A driver-side race refused attachment and submission while an operation was pending.
- [x] 1.4 @regression (agent) attach while the host refuses new clients -> The seventeenth client was disconnected without a reply, and the attach process ended as if nothing had happened. The refused hello now gets `-32004` and its own request ID before the connection closes. A private endpoint with the full 16 clients confirmed the reply and the clean end of the stream.

## 2. Compatibility

- [x] 2.1 @runtime (agent) exercise reviews, queueing, disconnect, cleanup and platform checks -> The selected macOS checks passed (9 runtime and 12 CLI including both closing-scope guards and all 9 process fixtures). Host and Windows-target Clippy passed for both packages. Native Linux and Windows execution remains with CI.
- [x] 2.2 @equivalence (agent) validate protocol examples and CLI reference -> The host and relay fixtures exercised the documented methods and error codes. Repository checks, format, documentation build and link/content checks passed.

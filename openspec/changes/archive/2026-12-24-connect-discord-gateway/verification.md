# Verification

## 1. Connected session [critical]

- [x] 1.1 @integration (agent) Drive a local HTTP and WebSocket gateway with a synthetic token -> The loopback HTTP and Socket test verified intents 4608, bot identity, filtered unaddressed events and group DMs, confirmed the sole recipient and retained a pending private event across rate limiting and caller cancellation.
- [x] 1.2 @runtime (agent) Interrupt a busy connection after requesting a heartbeat -> The worker answered while the application was idle, resumed from sequence 2 after an interruption, detected a missing heartbeat acknowledgement and retained the ninth queued message across reconnection. Server redelivery kept the same message ID.
- [x] 1.3 @regression (agent) Reject invalid credentials, endpoints, frames and unusable sessions -> Malformed and binary frames, an oversized frame, invalid identity and resume host, unauthorized origin, exhausted starts, synthetic token refusal and nonresumable closure all produced fixed errors on loopback. No live Discord session was opened.

## 2. Delivery and media [critical]

- [x] 2.1 @integration (agent) Exercise text and audio sends including refusal and lost confirmation -> The HTTP fixture verified two distinct reply nonces, suppression of mentions and a fixed audio file. It observed rejection, a two-second rate limit, mismatched destination, lost acknowledgement and uncertain server failure without a duplicate request.
- [x] 2.2 @integration (agent) Fetch a file through the test CDN and exercise invalid or excessive responses -> The local CDN fixture accepted the original signed query with no authorization header. Excess declared, streamed or actual sizes, partial responses, wrong channels, unsafe paths, foreign instances and redirects failed as required.

## 3. Repository checks

- [x] 3.1 @integration (agent) Run the gateway checks, dependency checks and reference documentation checks -> Cargo added tokio-tungstenite and tungstenite 0.30.0 without changing existing versions. The 35 gateway tests passed on macOS, including ten Discord checks. Host Clippy, Windows-target Clippy with the documented build shims, documentation build and content checks, links and anchors all passed. Cross lint alone does not show Windows behavior.

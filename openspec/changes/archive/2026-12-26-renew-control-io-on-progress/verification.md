# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Advance a controlled clock past the old limit as an attached client accepts a message in pieces -> Reproduced the early disconnect under a controlled clock. The standard stream now accepts a slow reader and waits for its flush. A stalled reader still times out.
- [x] 1.2 @integration (agent) Exercise partial handshakes, frame boundaries, cancellation, delayed writes, and detachment -> All 12 control tests passed on macOS, including a real private endpoint, partial reads across cancellation, exact and over-limit frames, silent clients and detachment. Host lint, docs and the cleanup audit passed. Cross-platform runs remain for CI.

# Tasks

## 1. Install and poll

- [x] 1.1 Build a fixed-origin authenticated client and verify identity, rejected credentials, timeout and redacted failure behavior against an isolated fixture.
- [x] 1.2 Poll bounded ordered batches with explicit cursor progress. Check repeated, malformed, irrelevant and reordered events, then verify request and response bounds.

## 2. Reply and transfer

- [x] 2.1 Deliver room-specific text with an explicit result for each part. Capture topic routing, rejection, rate limits, wrong acknowledgements and ambiguous outcomes with no automatic resend.
- [x] 2.2 Resolve a file only on explicit caller request. Verify reference binding, traversal and redirect refusal, declared and streamed byte limits and returned media on a fixture.
- [x] 2.3 Send bounded caller-supplied audio to the exact destination. Inspect multipart bytes and refusal outcomes with synthetic non-speech data.

## 3. Compatibility

- [x] 3.1 Describe transport, privacy, limits and recovery. Review locked dependencies and verify package tests, affected native and static gates, public documentation and Cospec.

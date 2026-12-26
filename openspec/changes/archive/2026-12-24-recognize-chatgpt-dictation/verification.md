# Verification

## 1. Checked speech transport [critical]

- [x] 1.1 @integration (agent) Send a fixed synthetic clip through the active subscription and inspect a local HTTP request -> Passed. A local HTTP peer received a single multipart file at /backend-api/transcribe. The exact 44-byte WAV header, sample bytes, account and credential matched. A 401 rotated once on the same route and preserved the request body.
- [x] 1.2 @integration (agent) Supply a missing or replaced session and invalid clips -> Passed. A wrong binding, removed login, replaced credentials, newly rebound account, empty or silent samples and oversized input generated no requests.
- [x] 1.3 @integration (agent) Return failed, redirected, oversized and unusable replies and interrupt a request -> Passed. Forbidden, duplicate, erroneous, control-bearing, blank and oversized replies yielded fixed errors. A redirect had no follow-up. The per-progress clock admitted a slow reply, refused silence, and dropping the pending request closed its connection and released the login guard.

## 2. Compatibility

- [x] 2.1 @regression (agent) Exercise connector tests and lint -> Passed 40 subscription and diagnostic cases and four local speech cases using the pinned model on macOS. Host and Windows-target connector Clippy, formatting and documentation build with local links passed. The wire peer was synthetic. A live login and service acceptance are deferred at the user's request.

# Tasks

## 1. Priming and client identity

- [x] 1.1 Accept empty priming data, record event IDs and retry values and verify split frames, malformed input and native initialization, listing and calls.
- [x] 1.2 Preserve exact metadata identity, require a non-root document path and reserve the cursor header. Verify native parser and schema parity.
- [x] 1.3 Exercise browser and device flows with isolated stores, grant refresh, protected use, logout and refusal when metadata support is absent.

## 2. Session renewal

- [x] 2.1 Distinguish session-bound 404 and renew once under the alias lock. Verify listing restart, failed call without replay, stale route refusal and replacement failure.

## 3. Interrupted responses

- [x] 3.1 Resume only by same-endpoint GET with the original headers and cumulative byte bound. Verify interrupted streams, server request replies, redirects and byte exhaustion.
- [x] 3.2 Honor retry pacing and stop on cancellation or stalled cursors. Verify controlled clock and native request counts.

## 4. Integrated checks

- [x] 4.1 Update protocol and configuration documentation and the public MCP reference. Verify documentation build and checks.
- [x] 4.2 Run affected package tests, lint, formatting and strict Cospec checks and record observed evidence.

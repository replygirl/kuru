# Verification

## 1. Cancellation at a pass boundary [critical]

- [x] 1.1 @regression (agent) Switch to Explicit inside the fast reviewer's last poll and return uncertainty -> Before the fix the human saw the fallback but the reviewer received two calls. The same test now records one fast call, the 41 input and 2 output tokens actually used, and a human denial.
- [x] 1.2 @regression (agent) Close the approval channel at that boundary -> The disconnected caller caused two calls before the fix. It now causes one call and receives PermissionRequired. No action can proceed.
- [x] 1.3 @unit (agent) Check the shared deadline and ordinary fallback paths -> Before the fix a ready allow at exactly eight seconds skipped the human boundary. Allow, deny and uncertainty at the deadline now each produce the timeout prompt without a second request. All three regression tests passed 40 consecutive runs apiece. Existing successful and interrupted two-pass usage tests passed.

## 2. Compatibility

- [x] 2.1 @integration (agent) Run permission checks, provider transport fixtures and lint -> All 35 targeted connector permission and provider tests passed, including the HTTP transport fixtures. Formatting, host lint and Windows target lint passed. No live provider was needed for this scheduling fix.

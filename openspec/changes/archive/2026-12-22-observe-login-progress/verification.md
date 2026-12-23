# Verification

## 1. Authentication evidence [critical]

- [x] 1.1 @regression (agent) capture a valid browser callback followed by a token exchange crossing the wait for authorization -> Valid callback plus a gated token response failed with login expired before the fix. Afterward the 15-second clock advance across a ten-second authorization wait produced one POST, HTTP 200 and a stored session.
- [x] 1.2 @integration (agent) advance the device clock across the waiting window and inspect captured requests -> The admitted device exchange now completes after the same controlled clock advance. A ten-millisecond default did not shorten a supplied 30-second grant, a one-second expiry prevented a later poll, and overflow failed closed.
- [x] 1.3 @regression (agent) split a real refresh response across its dispatch window and read the isolated record -> The split token reply failed on the old dispatch deadline. The same real socket delivered the last bytes after the four-second grant with exactly one POST and generation one on both the caller and the isolated store.
- [x] 1.4 @integration (agent) exercise stalled transfer, pre-dispatch expiry, caller loss, logout and invalid callbacks -> 55 authentication and retry tests passed on macOS, including stalled socket, lost caller, rejected grant, invalid callback, expiry and revocation. The real-login test remained ignored.
- [x] 1.5 @e2e (agent) check desktop handoff, lints, docs, formatting and spec validation -> All six CLI authentication fixtures passed, including the delayed Unix launcher. Connector host and Windows-target lint, format, docs and strict preflight passed locally. Native Windows behavior remains for CI.
- [~] 1.6 @manual (human) fresh live ChatGPT sign-in and revocation -> defer: maintainer requested live sign-in and logout after the remaining implementation. All local tests used isolated fake grants.

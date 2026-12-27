# Verification

## 1. Explicit source and transfer [critical]

- [x] 1.1 @integration (agent) Exercise public source parsing, a pinned repository and a local-only destination through the production entry -> The source parser preserved a 40-digit commit in the codeload URL, normalized hex case, rejected unsafe coordinates, abbreviated and moving refs, URL credentials, queries and fragments, and blocked loopback through the public entry.
- [x] 1.2 @integration (agent) Exchange a binary archive with a loopback fixture through the checked request and stream reader -> A loopback server returned non-UTF-8 bytes exactly at its configured bound. The request asked for identity encoding with the expected pinned origin and contained neither authorization nor cookies.
- [x] 1.3 @integration (agent) Exercise redirects, partial replies, unexpected encodings, size lies and stalls -> Local fixtures refused redirects, 404, partial responses, repeated and unsupported content encodings, excessive declared or chunked data, a short body and a stalled resolver. They returned no archive on failure.

## 2. Existing behavior

- [x] 2.1 @regression (agent) Run public web-fetch transport and projection fixtures, formatting and connector lint -> All 16 web transport and projection tests passed on macOS. Both native and Windows-target connector Clippy tasks passed with warnings denied. Native Linux and Windows execution is covered separately in CI. No live repository fetch was needed for these fixtures.

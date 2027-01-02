# Tasks

## 1. Publisher

- [x] 1.1 Add a timing regression and observe it fail on the existing serial waits before verifying the corrected bound.
- [x] 1.2 Separate acknowledged platform submission from public confirmation and verify that missing records share one bounded wait with full checks before downloads and launcher publication.
- [x] 1.3 Exercise the pinned client with independent visibility times and verify interruption, restart, lost replies, redaction and fail-closed behavior in the isolated suite.

## 2. Operations

- [x] 2.1 Document the shared wait and recovery procedure, then check the site, tooling and cospec records. The archive commit follows this one

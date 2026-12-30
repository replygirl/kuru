# Verification

## 1. Initial paint and welcome result [critical]

- [x] 1.1 @regression (agent) verify the initial dark composer when the read includes the next frame -> The macOS PTY trace contained a complete first frame, its query and a second cursor trailer. The joined-read regression failed with the old suffix assumption and passed after decoding the bytes immediately before the first query. Missing, early and incomplete cases still failed the predicate.
- [x] 1.2 @integration (agent) observe empty, populated, hidden and superseded lookups -> The welcome tests observed no requested paint on an empty catalog, failed read, hidden dialog or stale rows. Visible new rows requested a paint. A cleared view asked for another frame to start its own lookup, with no stale preview.
- [x] 1.3 @e2e (agent) run the Unix automatic theme, resume and inspection fixtures -> All 16 focused tests and scoped TUI lint passed. Real terminals preserved the draft and used a single query on light, dark and silent replies. The session-resume, Parts inspection and turn detail fixtures passed at their original sizes.

# Verification

## 1. Changed fixtures [critical]

- [x] 1.1 @integration (agent) Change one of two constructors with the same name -> Passed the real Git fixture with two constructors named start and a third caller in another file. The unrelated constructor stayed out.
- [x] 1.2 @integration (agent) Change a library helper called through a native fixture executable -> Passed both fixture targets. A mode that calls another mode selected the right launcher. A direct binary edit reached its callers. Unrelated tests stayed out.
- [x] 1.3 @integration (agent) Replay the affected historical diffs through the selector -> The notice_https.rs diff from c27b2639a alone gained both doctor tests (6 to 8 filters). The Windows library diff c814172a3..5c272139d gained the missing console case (3 to 4). The later direct binary edit through 2253cb63d included the key tests. Shell lint, delivery validation Clippy and docs checks passed on macOS.

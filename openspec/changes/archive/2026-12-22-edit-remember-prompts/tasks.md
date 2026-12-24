# Tasks

## 1. Project submissions

- [x] 1.1 Add a checked composer append and bounded active-session projection with a pinned local protocol read. Verify request coverage and ownership using the embedded memory service.
- [x] 1.2 Save the unexpanded input at dispatch and load a fresh recall snapshot asynchronously. Verify origin, current session order, unavailable and omitted history, cancellation and session changes.

## 2. Reversible editing and search

- [x] 2.1 Group edits deterministically and verify undo and redo of typing, deletion, chip removal, paste, completion and recall with bounded history and session resets.
- [x] 2.2 Add word motions and erasure, wrapped Shift selection, copy, cut and replacement. Test canonical graphemes, hidden paste protection, clipboard failures, queue and modal priority.
- [x] 2.3 Render selection, highlighted matches, session and navigation cues. Check bidirectional search, no results and restoration in normal and monochrome frames.

## 3. Acceptance and delivery

- [x] 3.1 Drive native terminals with new chords at 80 and 120 columns and check exact provider payloads after editing and after relaunch.
- [x] 3.2 Exercise simultaneous real sessions, restart, project isolation, lifecycle and purge. Verify the exact retained composer data and absent private or scripted sources.
- [x] 3.3 Publish controls and memory scope and verify docs, local regressions, formatting, host and Windows lint and typechecks.

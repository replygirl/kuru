# Verification

## 1. One layout, unchanged bounds [critical]

- [x] 1.1 @unit (agent) round-trip policy declarations and malformed alternatives -> All 122 core tests passed. Round-trip checks cover the grouped layout, one-way store access, plan and correction settings. Unsafe names, overlapping groups, unknown actors, withheld notes and candidate views failed as expected.
- [x] 1.2 @equivalence (agent) run mode baselines, consolidation and visibility tests -> The core suite included every built-in baseline. 36 runtime tests passed including provider baselines, source-specific fit, grants and visibility, alternate consolidation, development and undo.
- [x] 1.3 @integration (agent) inspect, compact, forget a selected note and reopen under alternate layouts -> The managed test compacted both sides of a layout move, checked the moved session cursor and visible raw tail, returned to the profile after a mode switch and removed exactly the revised note, retaining the dream note and public transcript.
- [x] 1.4 @integration (agent) back up and restore the alternate material -> The checked service fixture changed layout and revised one note before native backup. After stopping the source it restored into a different project and verified the retained descriptor, revised note, each session's captured rows and the absence of later writes.

## 2. One checked move [critical]

- [x] 2.1 @integration (agent) move existing histories, notes, summaries and cursors in real Dolt -> Real Dolt moved two sessions and unattributed history, plus retained notes for multiple identities including an archived part and a relationship. The test compared exact sequences and cursor digests, checked the old namespaces at the original revision, and found one move commit.
- [x] 2.2 @integration (agent) try an orphan, competing driver, pending candidate and interrupted move -> A competing selected driver, active candidate, missing private owner and a populated removed store all blocked the move. Dropping the staged SQL transaction and closing its connection left the original head, rows and absent descriptor intact.
- [x] 2.3 @eval (agent) capture provider input after a move and exercise lifecycle recovery -> The reopened resume fixture preserved session, mode and sequence. Captured calls included the actor’s moved summary and current-session tail and excluded foreign, unattributed and withheld literals.
- [x] 2.4 @runtime (agent) exercise checked service operations and compare the authenticated protocol inventory without recording -> The 2.7 pin was regenerated with the two mutations, layout and refusal variants and driver-bound revision request. A clean no-recording pass checked the protocol and classification. A managed-service writer then used both operations successfully.

## 3. Authority to revise [critical]

- [x] 3.1 @eval (agent) run a scripted part through a permitted revision and its next request -> The real runtime offered a scripted actor the typed tool and reference. Its first request saw the original, its second saw only the replacement. A separate real-store historical read returned the original text.
- [x] 3.2 @integration (agent) attempt a stale, foreign, summary, withheld and policy-denied revision -> Core checks denied pre-threshold, wrong-phase and candidate grants. The store rejected stale text, other owners, wrong-session driver proof, private history and a dream summary. The provider test denied revision to the withheld peer and found no tool for it.

## 4. Delivery

- [x] 4.1 @regression (agent) check formatting, host and target lint, documentation and strict Cospec -> Strict validation and managed checks were clean. Formatting, host Clippy for core, memory and runtime, Windows-target Clippy for memory and runtime, documentation build and link checks passed. The closed reference variant now rejects unknown fields. The switch test also verifies an orphan refuses before changing the selected session or live head.
- [~] 4.2 @runtime (agent) distinguish local native from cross-target checks -> defer: Fixtures used native macOS with bundled Dolt and isolated service clients. Linux and Windows execution stay on their existing native CI jobs. No live credentials or duplicate coverage run.

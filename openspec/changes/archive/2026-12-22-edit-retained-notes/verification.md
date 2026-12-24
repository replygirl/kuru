# Verification

## 1. Exact live change [critical]

- [x] 1.1 @integration (agent) replace one note on an isolated real store and inspect prior history -> A managed macOS Dolt fixture compared the original row and prior revision with the corrected role, sequence, neighbors, other identity, conversation and membership. The exact edit label and one revision were present.
- [x] 1.2 @integration (agent) attempt stale, missing, foreign, non-note, inactive view and unknown targets -> Stale wording, wrong mode, foreign and missing sequences, private history, a candidate, a readonly attachment, blank, oversized and identical replacements failed without changing the live head. A retained relationship and an archived part could each be corrected.
- [x] 1.3 @runtime (agent) exercise the service, lost reply reconciliation and protocol pin without recording -> The checked service delivered the write to its owner before the caller dropped its reply. The next mutation was fenced. A single committed receipt reconciled it, with identical read-only history. The corrected classification table and no-recording 2.9 pin passed in 15 focused memory tests.
- [x] 1.4 @integration (agent) edit while a dream candidate exists -> The candidate kept its branch and earlier wording as live memory advanced. Reconciliation adopted the correction and promotion retained it. After another layout move and edit, bounded history returned both original revisions in order, without a duplicate merge or move entry.

## 2. Personal correction and inspection [critical]

- [x] 2.1 @e2e (agent) use the CLI without provider credentials -> The built CLI edited one Freudian note using saved preferences with the responses key absent, named the canonical mode, identity and sequence, and reported retention and unchanged derivatives. The bounded history showed the person, prior text and revision. The wrong mode, legacy-only project and a foreign sequence failed. The neighboring forget still returned its separate receipt. Help and CLI fixtures both passed.
- [x] 2.2 @eval (agent) capture subsequent owner and peer requests in default and opt-in modes -> A scripted provider fixture in each policy captured current wording for the owner only. The authorized mode alone included its correction notice. The prior wording stayed in history under its exact parent and the compact summary cursor was unchanged.
- [x] 2.3 @equivalence (agent) rerun four mode baselines and selected forget -> 12 focused runtime tests passed including all four mode baselines and a checked actor revision followed by selected forget. The saved CLI forget receipt is also checked alongside the new edit command.

## 3. Interactive actions [critical]

- [x] 3.1 @e2e (agent) drive a real terminal through correction and neighboring forget -> In a real macOS PTY the built application edited a note at 80×24, named the mode, owner and sequence, and explained retention and unchanged derivatives. At 120×36 it warned about forgetting by sequence, removed a neighbor and returned the separate receipt. Escape restored the unsent draft and normal terminal state. Reopening the private store found only the corrected row, the prior wording in history and no composer entries.
- [x] 3.2 @regression (agent) inspect bounded frames and modal key handling -> Ten UI tests passed. At 40×16 I inspected the selected note and both actions. Render assertions also cover 80×24, 120×36, 2×1, the sequence-only forget warning, key and paste cancellation, scroll clamping, grapheme motion, the prompt queue and private draft isolation.
- [~] 3.3 @runtime (agent) distinguish native terminal evidence from target checking -> defer: Native macOS PTY passed. Windows-target Clippy checked the same terminal fixture through ConPTY. The native Windows and Linux runs remain for the existing CI platforms since this workstation runs macOS.

## 4. Delivery

- [x] 4.1 @regression (agent) run scoped static checks, docs, Cospec and managed checks -> Host Clippy passed for core, memory, runtime and terminal. Windows-target Clippy passed for memory, runtime and terminal. Format checks, documentation build and local links, strict change validation and the managed integration drift check passed. CI owns workspace coverage. No credentialed or live provider checks were needed for this local change.

# Tasks

## 1. Native terminal evidence

- [x] 1.1 Use physical rows for the whole reply and adjacent call states in queue.rs and batch_wave.rs. Verify replies from all modes, the retained read and the cancelled read on the same turn.
- [x] 1.2 Check the review placeholder and literal editor position in windows_terminal.rs and windows_recall.rs. Exercise hidden, misplaced and correct cursor positions and keep the durable prompt comparison.
- [x] 1.3 Resolve diff emphasis against terminal cells in tool_cards.rs. Verify the changed word, the separator and distinct syntax colors on rendered diffs.
- [x] 1.4 Run focused terminal tests and both lint targets before submitting the same inputs to the hosted Windows console.

## Evidence

The first Windows run of #559 exposed logical row joining, a new review prompt, a stale character counter and a byte offset used as a display column. Reading the six logged replies at their physical width recovered the expected complete answers. A local single-edit replay also showed that the narrow toolbar contained “Parts” and the short history no longer scrolled. The replay passed at 80 and 120 columns with a preceding read-only /units result and checked both header clicks at 80 and 136 columns.

The focused macOS run passed all 20 enabled cases. Two ignored subprocess fixtures ran under their parent tests. The checks covered all six modes, real approvals, notification and voice input, recall, cancellation, styled diffs and literal commands. Empty prompts, hidden or misplaced cursors and swapped call outcomes were checked separately. Formatting and both host and Windows-target lint passed. Actual ConPTY execution requires the hosted Windows rerun.

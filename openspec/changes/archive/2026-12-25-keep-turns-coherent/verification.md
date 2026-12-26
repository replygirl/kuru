# Verification

## 1. No completed work is lost inside a turn [critical]

- [x] 1.1 @regression (agent) Over the real Responses transport, consult a peer that waits for its own tool results, once sorted before and once after the requester -> Before the change its next request had no `function_call_output`: the result came twice as plain text. Now it carries its encrypted reasoning, one call and one result, in both orders. A second test found the duplicate in the request itself (2 results before, 1 now), so every provider benefits.
- [x] 1.2 @regression (agent) Archive a third part from another session while a peer's ending is being recorded -> Before the change that part lost its draft and another one spoke. Now it answers, the ending is recorded, and it no longer speaks in the next turn. The second session acts when the held request signals it, without a timed wait.
- [x] 1.3 @regression (agent) Run an exchange whose second speaker has no place, and one each whose second request fails, returns a tool call and is empty -> Without a place the old code still made the speaking request. Now it makes none. The three failures, and a first answer too long to pass on, keep the first answer with a label that names who did not reply. Each following turn completed a full exchange. Cancelling during the second request still stops the turn.

## 2. Selection follows the declaration

- [x] 2.1 @regression (agent) Let a part that may not speak report through a declared link -> Before the change an unrelated part was chosen at 0.5. Now the linked part is chosen at 0.75, the saved level agrees, and the source is not chosen.
- [x] 2.2 @regression (agent) Fail the tier that took over while the first tier is healthy -> Before the change the turn failed with every peer reported as failed. Now the first tier answers in the same turn and opens the next one. With both failing, each is asked once and the turn ends.
- [x] 2.3 @unit (agent) Resolve a mode whose exchange names an ineligible second speaker -> The old code accepted it. The refusal now names `expression.voices` and `runtime.public_drivers`.

## 3. A mode's version covers its behavior

- [x] 3.1 @regression (agent) Change an arrangement or conflict decision, a named kind, a blend or a prompt -> The goldens now record these decisions, and the pinned digests failed until they were updated. The wording test failed for each prompt missing from the common list. Changing any listed prompt changes the prompt digest.
- [x] 3.2 @unit (agent) After the review, include the internal-matter line of an internal procedure in the prompt list -> The wording test found it in the list, and the procedure tests saw the same text in the request as before.

## 4. Existing behavior

- [x] 4.1 @integration (agent) Run the full core and runtime suites and the terminal tests that show labels and versions -> On macOS all 192 core tests passed, and at the final code all 457 runtime tests. A first full runtime run had one failure, a test that looked up a consultation by the old actor key. The selected terminal tests passed: labels, versions, inspection, drivers, relationships, headless output and the safety checks. Clippy reported nothing for the three packages on macOS, or for the runtime and terminal packages on Windows x64. The docs checks passed.

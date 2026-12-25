# Verification

## 1. Emoji and held keys reach the prompt [critical]

- [x] 1.1 @regression (agent) Send Windows Terminal records for an emoji and for held keys through ConPTY without the fix -> The drafts read `classic 👍 then  done`, without the second emoji, and `> xykeep1 done`, with one press each for three x, two y and two Backspace (windows-latest job 160308358292).
- [x] 1.2 @e2e (agent) Send the same records to the real application with the fix -> The drafts and submitted prompts matched exactly: `classic 👍 then 😀 done` and `> xxxyykeep done`. Ctrl+A and Ctrl+E in the second test each acted once (windows-latest job 160318269837).

## 2. The console reader is exact

- [ ] 2.1 @integration (agent) In a private console, add a repeat while a press is being read -> it arrives as its own press, and presses that merged are counted
- [ ] 2.2 @integration (agent) Read halves of a character between focus, mouse and key records -> releases of halves disappear and everything else keeps its order

## 3. Other input still works

- [x] 3.1 @integration (agent) Send a paste with bracketed-paste marks to the real application -> Only its text was typed, including `’` (windows-latest job 160318269837). This also held before the change (job 160308358292).
- [~] 3.2 @integration (agent) Run the existing terminal tests on Windows x64 and Windows on Arm -> defer: pull request checks select only part of them. One dispatched full CI run covers them before the merge, and the pull request records the result.

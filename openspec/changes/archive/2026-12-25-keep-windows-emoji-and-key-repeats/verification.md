# Verification

## 1. Emoji and held keys reach the prompt [critical]

- [x] 1.1 @regression (agent) Send Windows Terminal records for an emoji and for held keys through ConPTY without the fix -> The drafts read `classic 👍 then  done`, without the second emoji, and `> xykeep1 done`, with one press each for three x, two y and two Backspace (windows-latest job 160308358292).
- [x] 1.2 @e2e (agent) Send the same records to the real application with the fix -> The drafts and submitted prompts matched exactly: `classic 👍 then 😀 done` and `> xxxyykeep done`. Ctrl+A and Ctrl+E in the second test each acted once (windows-latest job 160318269837).

## 2. The console reader is exact

- [x] 2.1 @integration (agent) In a private console, add a repeat while a press is being read -> A press counted three times gave three, and the late repeat arrived as its own press. Without a record between them, two presses merged and gave two (windows-latest job 160338909095).
- [x] 2.2 @integration (agent) Read halves of a character between focus, mouse and key records -> Releases of halves disappeared, everything else kept its order, and no record was left behind (windows-latest job 160338909095).

## 3. Other input still works

- [x] 3.1 @integration (agent) Send a paste with bracketed-paste marks to the real application -> Only its text was typed, including `’` (windows-latest job 160318269837). This also held before the change (job 160308358292).
- [~] 3.2 @integration (agent) Run the existing terminal tests on Windows x64 and Windows on Arm -> defer: pull request checks select only part of them. One dispatched full CI run covers them before the merge, and the pull request records the result.

## 4. Keys still work where the console refuses input writes [critical]

- [x] 4.1 @regression (agent) Read a held key at a lower integrity level than the console host, and with a read-only standard input, before the write became optional -> Both reads ended with `Access is denied` (windows-latest job 160380236225). Each fixture first confirmed that the console refused a write.
- [x] 4.2 @regression (agent) Press single keys in the real application at a lower integrity level, before the write became optional -> Kuru exited on the first key with `Error: terminal input`, caused by `Access is denied` (windows-latest job 160400457946, on a temporary branch). An earlier form of this test sent all keys at once and passed without the fix, because no press was last in the queue.
- [x] 4.3 @e2e (agent) Repeat all three with the fix -> The held key gave its three counted presses in both cases (windows-latest job 160403038980), and the application showed each key and exited normally (windows-latest job 160403038909).

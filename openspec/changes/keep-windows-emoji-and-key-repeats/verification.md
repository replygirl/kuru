# Verification

## 1. Emoji and held keys reach the prompt [critical]

- [x] 1.1 @regression (agent) Send Windows Terminal records for an emoji and for held keys through ConPTY without the fix -> The drafts read `classic 👍 then  done`, without the second emoji, and `> xykeep1 done`, with one press each for three x, two y and two Backspace (windows-latest job 160308358292).
- [ ] 1.2 @e2e (agent) Send the same records to the real application with the fix -> the draft and the submitted prompt match exactly

## 2. The console reader is exact

- [ ] 2.1 @integration (agent) In a private console, add a repeat while a press is being read -> it arrives as its own press
- [ ] 2.2 @integration (agent) Read halves of a character between focus, mouse and key records -> releases of halves disappear and everything else keeps its order

## 3. Other input still works

- [ ] 3.1 @integration (agent) Send a paste with bracketed-paste marks to the real application -> only its text is typed
- [ ] 3.2 @integration (agent) Run the existing terminal tests on Windows x64 and Windows on Arm -> they pass

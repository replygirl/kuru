# Verification

## 1. Emoji and held keys reach the prompt [critical]

- [ ] 1.1 @regression (agent) Send Windows Terminal records for an emoji and for held keys through ConPTY without the fix -> the emoji is missing and each held key acts once
- [ ] 1.2 @e2e (agent) Send the same records to the real application with the fix -> the draft and the submitted prompt match exactly

## 2. The console reader is exact

- [ ] 2.1 @integration (agent) In a private console, add a repeat while a press is being read -> it arrives as its own press
- [ ] 2.2 @integration (agent) Read halves of a character between focus, mouse and key records -> releases of halves disappear and everything else keeps its order

## 3. Other input still works

- [ ] 3.1 @integration (agent) Run the existing terminal tests on Windows x64 and Windows on Arm -> they pass

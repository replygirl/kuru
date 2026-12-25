# Verification

## 1. Characters missing from the keyboard layout reach the prompt [critical]

- [x] 1.1 @regression (agent) Type quotes, a dash, an ellipsis and letters through ConPTY on Windows without the fix -> The draft read `Plain text, then wed quote this  or wait with ж, é and 猫 done`: all five punctuation marks were missing and every letter arrived. Raw key records lost only the Alt code (windows-latest job 160225713207).
- [ ] 1.2 @e2e (agent) Type the same text and a combining accent into the real application through ConPTY with the fix -> the draft and the submitted prompt match exactly

## 2. Other keys behave as before

- [ ] 2.1 @integration (agent) Send Windows Terminal key records for an Alt code, Shift released before a letter, a dead key and Alt+B -> each character appears once and Alt+B only moves the cursor
- [ ] 2.2 @integration (agent) Run the existing native terminal tests on Windows x64 and Windows on Arm -> they pass
- [ ] 2.3 @unit (agent) Look at queued console records in the platform fixture -> only an Alt key-up with a character is recognized, and a stopped wait returns

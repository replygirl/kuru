# Verification

## 1. Characters missing from the keyboard layout reach the prompt [critical]

- [x] 1.1 @regression (agent) Type quotes, a dash, an ellipsis and letters through ConPTY on Windows without the fix -> The draft read `Plain text, then wed quote this  or wait with ж, é and 猫 done`: all five punctuation marks were missing and every letter arrived. In a second test, raw key records read `Abé one not two done`: they lost the Alt code and also one of two held-key `b` presses, which the console merges into one record. That second loss is a separate defect (see the non-goals), so a single tap of `b` then replaced the held-key input (windows-latest job 160225713207, on bf6f46ed2).
- [x] 1.2 @e2e (agent) Type the same text and a combining accent into the real application through ConPTY with the fix -> The draft and both submitted prompts matched exactly (windows-latest job 160233582966).

## 2. Other keys behave as before

- [x] 2.1 @integration (agent) Send Windows Terminal key records for an Alt code, Shift released before a letter, a dead key and Alt+B -> The draft and prompt read `Abé’ one not two done`: each character appeared once, the dead key's release added nothing and Alt+B only moved the cursor (windows-latest job 160233582966).
- [~] 2.2 @integration (agent) Run the existing editor, mouse, focus and resize tests on Windows x64 and Windows on Arm -> defer: pull request checks select only part of them. One dispatched full CI run covers them before the merge, and the pull request records the result.
- [x] 2.3 @unit (agent) Look at queued console records in the platform fixture -> Only an Alt key-up with a printable character was recognized, looking did not remove it, and a stopped wait returned (windows-latest job 160233582944).

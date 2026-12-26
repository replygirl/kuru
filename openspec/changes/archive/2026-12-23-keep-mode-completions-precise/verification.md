# Verification

## 1. Palette suggestions [critical]

- [x] 1.1 @regression (agent) type /mod in the native terminal with the updated model usage assertion -> With the new per-part usage string the real PTY still failed before the change, showing /parts and 1/3. After changing the summary the completed frames showed 1/2 then 1/1. Both native palette cases passed.
- [x] 1.2 @e2e (agent) exercise completion, Tab, Escape, argument selection and explicit dispatch in the native PTY -> The native fixture drove Tab, Escape, argument choice and status dispatch, verified a single status result and observed zero provider requests. The 12, 36, 40, 80 and 120 column palette check also passed.

The observations above are from the branch where the two edits were made. See
the proposal for the changes that carried them to main.

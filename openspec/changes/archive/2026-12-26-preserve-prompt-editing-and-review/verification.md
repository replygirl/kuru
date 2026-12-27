# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Start with a linked personal settings directory, with and without a key file -> Linked directories, denied file aliases and missing files passed in the bindings suite. Three native personal-directory, invalid-file and editor PTY cases passed on macOS.
- [x] 1.2 @e2e (agent) Use terminal shortcuts after recall and send modified editing events and unavailable Alt commands -> Reproduced dropped edits, leaked letters and lost search before the fixes. All selected binding and editing checks passed. Two real terminal cases then passed after synchronizing picker dismissal and checking the singular turn label, including grant and refusal through remapped keys. Windows ConPTY remains for native CI.
- [x] 1.3 @regression (agent) Feed an interrupted background response into an active question -> The original integration did not compile against the current question page and edit state. The corrected integration passed the selected background and question cases, including unread pages and large forms.
- [x] 1.4 @regression (agent) Review shell settings with a write path and network configured -> The configured shell layering and default authority regression passed, as did the connector grant fixture checking the displayed locations and private tool projection.

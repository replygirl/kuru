# Verification

## 1. Terminal speech [critical]

- [x] 1.1 @e2e (agent) Drive the built terminal through a PTY with isolated capture and playback -> The two real terminal tests passed with a deterministic device. At 100 × 34 I checked the local recording and playback indicators, editable returned text, final public reply and stop. A rewrite hook, permission request and export matched typed input.
- [x] 1.2 @integration (agent) Exercise permission and interruption paths including cancellation and loss of device or account -> The focused app run passed 55 checks including hidden-source refusal, focus loss, cancel, device failure and pending review. Six subscription tests used isolated HTTP, including a changed login during transcription. No real microphone, account or paid call was used.
- [x] 1.3 @integration (agent) Exercise a multi-speaker reply with private activity and replay -> The ordered playback test verified distinct assignments and excluded private, unbound and hidden text. The PTY read the public reply. Local synthesis and recognition also round-tripped an in-memory sample in the installed offline engine diagnostic.

## 2. Compatibility

- [x] 2.1 @regression (agent) Check both presentations, key remapping, ordinary typed input and help -> The separate raw --plain PTY check passed with a personal toggle and announcements. Checked the key map, source choices, help, narrow displays and input after device error. No automatic submission occurs.
- [x] 2.2 @regression (agent) Run terminal checks, host and Windows lint and documentation checks -> Host and Windows lint, app and connector type checks, repository closing guard and docs checks passed. The combined preview supplied the separate SDK plain default. Native Windows execution is pending CI.

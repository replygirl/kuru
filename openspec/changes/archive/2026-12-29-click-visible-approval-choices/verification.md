# Verification

## 1. Visible decisions [critical]

- [x] 1.1 @integration (agent) click eligible choices in compact, wrapped, once-only and instruction reviews -> Compact and wrapped tool prompts at 40, 80 and 120 columns accepted each option from the first to the last cell of its label. Once-only prompts exposed only two choices. Instruction decisions honored the manifest's persistence flag. A second release returned no answer.
- [x] 1.2 @e2e (agent) use a real terminal and a held tool fixture with remapped controls -> The real terminal with a held loopback provider used 0 deny and 7 once. Clicking scope text did nothing. Denial left queued.txt absent, the next approval wrote the exact requested text, and both retained the unsent draft.
- [x] 1.3 @e2e (agent) choose a visible additional workspace review option -> The skill-selection PTY saw one request before the click, then observed the selected skill material in the continuing provider request after Continue once.

## 2. Interrupted and hidden gestures [critical]

- [x] 2.1 @regression (agent) interrupt a press by a replacement request, resize, drag, focus change, other input or different release -> Unit tests covered an identical replacement, repaint, resize, lost focus, typing, paste, drag, modified mouse gestures, wrong button and changed release. Only a matched press and release on a still-enabled choice answered.
- [x] 2.2 @regression (agent) exercise disabled capture, non-options, hidden controls, tiny screens, keyboard and plain mode -> Disabled capture, plain mode, an incomplete layout, disabled choices, a preview containing the words of a choice and spaces between choices stayed inert. All 48 targeted checks passed, including the keyboard, plain, terminal and visual cases. TUI lint and docs checks passed.
- [x] 2.3 @manual (agent) inspect completed review frames at practical widths -> The 80×30 and 120×30 captured reviews showed the exact scope, preview, remapped labels with aliases and held draft together. The built keyboard page exposed the approval entry in Chromium, Firefox and WebKit.

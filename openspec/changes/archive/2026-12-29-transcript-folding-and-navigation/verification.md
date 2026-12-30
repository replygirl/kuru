# Verification

## 1. Fold and reveal prompts [critical]

- [x] 1.1 @integration (agent) render and activate controls with keys and mouse at varied widths -> Rendered 80, 140 and 188 column previews matched the wrapped height. Clicking the first of two prompts changed only that prompt. Alt+8 on the selection collapsed it, and stale coordinates did nothing.
- [x] 1.2 @regression (agent) exercise search, copying, drafts, resizing and repeated frames -> Search revealed a hidden Unicode prompt match and Escape restored the fold. The clipboard received every original byte. Reflow retained text anchors and an unchanged redraw required no new measurement.
- [x] 1.3 @manual (agent) inspect interactive terminal frames and help -> Inspected the completed 80-column PTY frame. The expanded prompt ended above Alt+8 Collapse and the unchanged draft. Binding tests verified custom Alt+9 and Alt+0 in labels and key help.

## 2. Return to live output [critical]

- [x] 2.1 @integration (agent) navigate from older content and return to the latest rows -> Mouse and Ctrl+PageDown tests left reading mode, preserved the draft and followed subsequent output. The PTY reached END_SINGLE_ITEM after crossing the saved page boundary.
- [x] 2.2 @e2e (agent) run the terminal under a real PTY -> The scoped TUI run passed 341 tests including four real PTY cases. On 96 fixture turns with a 70,000-line reply the 120/80-column case clicked a fold, collapsed by key, jumped back from the earlier page and restored the terminal. Scoped Clippy and docs checks passed. The opt-in paid live review stayed disabled.

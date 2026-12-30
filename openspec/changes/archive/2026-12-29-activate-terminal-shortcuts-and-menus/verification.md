# Verification

## 1. Actions and selection [critical]

- [x] 1.1 @integration (agent) activate settings and composer controls at different widths, including changed key bindings -> The screen tests clicked the model name containing “F5”, theme picker, Help, New line, Undo and Send at different widths. The PTY used personal Ctrl+L and Ctrl+T bindings to set the requested model and deliver the exact draft.
- [x] 1.2 @regression (agent) extend and replace ranges through wraps, Unicode clusters and compact pastes -> Selection across a soft wrap, a double-cell character, a combining mark and a 600-byte compact paste preserved valid source boundaries. Replacement followed by Undo restored the literal draft.
- [x] 1.3 @integration (agent) operate waiting drafts and change their order between paint and click -> Unit tests selected, edited and discarded local messages by ticket and ignored a vanished ticket. The held provider saw only the initial prompt, with the remaining draft back in the editor.

## 2. Menus and ownership [critical]

- [x] 2.1 @integration (agent) choose from filtered pickers, commands and paths -> Filtered and scrolled model rows accepted the displayed ID. A command suggestion filled the draft without sending. The file picker toggled ignored entries and inserted a selected path in a live PTY, with no submission until Enter and no file body in the request.
- [x] 2.2 @regression (agent) exercise capture release, approval, resize, editing overlays and clipped controls -> The tests ignored covered controls, incomplete labels, a replaced picker option, resize, a pending key, turn start and settlement and released capture. Existing approval and review suites passed.
- [x] 2.3 @e2e (agent) click settings, editor controls and waiting-message actions in native terminal fixtures -> The native terminal suite passed the remapped model, send and queue test along with existing keyboard, review and interaction scenarios. The broad local run passed 369 tests. The paid human evaluation stayed off. TUI lint and documentation checks passed.
- [x] 2.4 @manual (agent) inspect narrow and wide completed frames -> Inspected completed 80x24 picker and 120x36 queue and composer frames, including the selected row, remapped labels, retained draft and separate action cells. Chromium also found the new Ctrl+Page Down, Alt+8 and Shift-click entries in the built reference.

# Verification

## 1. Inspect public exchanges [critical]

- [x] 1.1 @integration (agent) click number, speaker and activity metadata in paired and stacked layouts -> inspection_uses_the_exact_number_speaker_and_activity_for_both_layouts passed with identical speaker labels across paired and stacked exchanges. The number, heading and usage opened the first response with prompt, time, speaker and counters, leaving copy selection available.
- [x] 1.2 @regression (agent) exercise scroll, resize, replaced messages, modal ownership, cards and copy -> The message_selection and inspection tests passed after resizing, replacing a projection, opening a picker and toggling tool cards. Detail dismissal kept the draft and original public messages.

## 2. Inspect a part [critical]

- [x] 2.1 @integration (agent) choose distinct sidebar identities including a part with no reply -> inspection_sidebar_disambiguates_names_and_relationships_without_changing_focus passed for duplicate labels, a silent part and a joint speaker. inspection_keeps_active_roles_and_boundaries_visible verified bounded wrapping of a long reply and dismissal while busy.
- [x] 2.2 @regression (agent) exercise older records and stale selections or failed reads -> inspection_reads_older_public_contributions_without_installing_the_page passed. The reader's page survived paging, a superseded response, a foreign session and a failed read. No underlying error text appeared.
- [x] 2.3 @e2e (agent) click visible parts and exchange headers in a real PTY -> real_pty_inspects_public_turns_and_parts_without_replacing_the_draft passed in a real PTY with the demo provider. Clicked welcome, live roster and settled exchange controls, resized, retained the Unicode draft and restored the terminal on exit.
- [x] 2.4 @manual (agent) inspect rendered frames at practical widths -> Reviewed captures at 120×35 and 80×24, including the wrapped part reply, welcome empty state, highlighted selection, close action and composer. The broader run passed 343 checks with only the opt-in paid review ignored. Local TUI lint and docs:check passed.

# Verification

## 1. Bound the public projection [critical]

- [x] 1.1 @integration (agent) create and query real project sessions with distinct modes and public prompts -> The real-memory welcome_recents_preserve_public_prompt_mode_and_active_session_order and continuation_skips_other_workspaces_and_refused_resume_preserves_the_driver tests passed. The newest prompts retained IFS and Jungian, the saved label and actual admission times. The current, removed and other-checkout sessions were absent.
- [x] 1.2 @regression (agent) check fallback, control text and missing timestamps -> preview_bounds_plain_public_text_and_ignores_other_blocks passed with a long Unicode paste, bidi and terminal controls, non-user content and reasoning blocks. The rendered legacy row omitted time and showed the missing-text fallback.

## 2. Resume from welcome [critical]

- [x] 2.1 @e2e (agent) open a real PTY, identify a saved session and click it -> real_pty_welcome_resumes_a_visible_conversation_and_rechecks_a_removed_choice passed in a native PTY. An older prompt resumed its full session ID, preserved the unsent Unicode draft through resize and restored the terminal at exit.
- [x] 2.2 @manual (agent) inspect compact and wide terminal layouts -> Inspected 120×35 and 80×24 PTY captures. Distinct rows, framework, UTC time, draft, /sessions hint and the available roles fit. An automatically repeated prompt label now appears only once. The smaller rendered case passed at 48×19.
- [x] 2.3 @integration (agent) test stale rows, late completions and unavailable reads -> A second terminal removed a displayed conversation and the original reported removal on click without losing the draft. The welcome_recents tests passed for resize, overlay, empty result, session switch and clear. The broader terminal run passed 334 checks with only the opt-in paid human review ignored. Runtime and terminal lint and docs:check passed locally.

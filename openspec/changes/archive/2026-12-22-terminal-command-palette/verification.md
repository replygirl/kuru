# Verification

## 1. Discover and fill commands [critical]

- [x] 1.1 @e2e (agent) examine completed terminal frames while narrowing matches and completing an argument -> Real macOS PTY showed /mod with usages and summaries, /model alone after narrowing, /mode followed by a local value and no inference requests while filling or closing.
- [x] 1.2 @integration (agent) exercise effective custom commands, collisions and local choices -> Approved /review rendered its captured description. Unapproved startup stopped at preflight and the registry rejected shadow help. Tests replaced only the active name or value, preserving adjacent arguments.
- [x] 1.3 @unit (agent) render narrow, short and wide frames with colour disabled and scroll -> Inspected NO_COLOR frames at 12×5, 36×7, 40×14, 80×24 and 120×40. The test caught a shortcut on the draft row at 36×7. After reserving that row all five sizes retained the highlight and caret. Navigation reached every command.

## 2. Input authority [critical]

- [x] 2.1 @e2e (agent) submit partial, exact, summary-only and consequential commands in a PTY -> The shared native PTY test opened the exact /mode picker, ran a shortened status once, treated a description-only match as unknown and kept the queued follow-up on partial quit.
- [x] 2.2 @e2e (agent) dismiss during a held turn with a visible queue -> With a fixture response held, /file Tab showed queued disposition. Escape closed suggestions and retained the waiting entry, then cancelled the turn and returned its text.
- [x] 2.3 @regression (agent) exercise modal priority, history, rename, paste and ordinary input -> 90 command, view and runtime tests, 13 native terminal tests and one visual test passed. Includes recall, custom command, session, cancellation, queue, prompt and paste cases.

## 3. Portability

- [~] 3.1 @integration (agent) run Windows ConPTY acceptance -> defer: Windows native ConPTY fixtures run on the Windows CI hosts. Both Windows test sources passed cross-target Clippy on macOS.
- [x] 3.2 @integration (agent) run formatting, lint and docs checks -> Host and Windows-target terminal lint, format check, VitePress build and documentation content checks passed.

# Verification

## 1. Tool continuations [critical]

- [x] 1.1 @regression (agent) Reproduce eight paged reads on a 12,000-token model window -> Before the fix a 68-byte new summary and eight receipts used 23,021 bytes, 45 beyond the available 22,976. The strengthened test now passes on the same model window with a 512-byte mandatory summary and all eight cursors intact.
- [x] 1.2 @integration (agent) Continue when permitted and refuse a true mandatory overflow -> Embedded runtime checks passed for summary retention, exact threshold crossing, refusal of true mandatory overflow and private recovery without another external effect.
- [x] 1.3 @regression (agent) Race cancellation against a completed native shell after permission work -> The native command fixture failed on a permission wake before the fix. It now observes the command’s own marker and passed in the selected suite and ten consecutive isolated reruns on macOS.

- [x] 1.4 @eval (agent) Check captured provider continuations with escaped content, a rolling summary and multiple calls -> The captured demo continuation preserved all eight paged results and the rolling summary. Real file contents included escaped quotes and UTF-8. Peer receipt redaction, line reconstruction and byte recovery also passed.

## 2. Integration [critical]

- [x] 2.1 @e2e (agent) Exercise integrated account, worker handoff and tool cancellation in a real terminal -> Five native macOS terminal tests passed using isolated local account and provider fixtures. They covered signed-out and approved account transitions, exit handoff, recovery with a new prompt and turn and member cancellation with completed results preserved.
- [x] 2.2 @regression (agent) Check merged actor recovery, docs, format, lint and repository contracts -> 31 focused library tests passed across the terminal app, connectors and runtime. Their host and Windows-target lint and host typechecks passed. Workspace formatting, docs build and link checks, managed drift and the repository audit passed. Native Windows and Linux execution and aggregate coverage remain in CI. No live providers used.

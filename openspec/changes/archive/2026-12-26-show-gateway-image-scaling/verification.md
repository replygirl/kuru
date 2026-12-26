# Verification

## 1. Sender-visible size change [critical]

- [x] 1.1 @regression (agent) Send an authorized 4096×4 photo to a group topic -> The original CLI returned only the public answer. The corrected answer included exactly one additional line, `[Image scaled from 4096×4 to 2048×2.]`, in the same Telegram topic.
- [x] 1.2 @e2e (agent) Inspect the topic reply, unsupported route, replay and synthetic provider request -> The provider received the original caption and the expected 2048×2 PNG bytes without the notice. The text-only provider retained its refusal. Replay produced the stored answer and recovery label without a new model call or size notice. Only the expected disclosure, answer and replay were sent.

## 2. Compatibility

- [x] 2.1 @integration (agent) Exercise unchanged dimensions and the adjacent gateway paths -> Three library tests passed, covering unchanged 3×2 images, portrait reductions, voice and scheduled answer selection. Four macOS CLI scenarios passed with temporary stores and local endpoints, including direct approval, named denial and one charged Discord check-in.
- [x] 2.2 @integration (agent) Check host lint, formatting and guides -> All-feature, all-target Clippy passed with warnings denied for `kuru`. Code formatting, docs build and content checks, local links and anchors, Cospec managed-file and Git whitespace checks passed. Live accounts were outside this isolated check. Native Windows, full-suite and coverage checks remain for integration CI.

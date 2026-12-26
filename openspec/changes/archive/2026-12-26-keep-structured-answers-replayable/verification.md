# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Select a reference with sibling fields and unsupported patterns -> A reference with description reproduced the strict selection failure. Five connector cases passed with sibling keywords and advanced patterns falling back, valid constraints staying eligible, and strict wire sizes checked.
- [x] 1.2 @e2e (agent) Complete a schema-checked turn and retry the last local submission -> Reproduced an input mismatch on a checked local retry. The reopened driver now requires the exact schema before new work and reuses the result after settlement with the same send count. Four real CLI cases passed, including a single file effect across retries, mismatch and invalid-schema refusal.
- [x] 1.3 @regression (agent) Require a correction after a tool in a mode with private history disabled -> A history-free three-part fixture passed. The same speaker received its question, read result and rejected answer once, without another tool offer or a fresh native receipt. The completed retry reused its result.

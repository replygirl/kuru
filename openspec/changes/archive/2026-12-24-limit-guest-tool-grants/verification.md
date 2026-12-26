# Verification

## 1. Separate tool authority on the same workspace [critical]

- [x] 1.1 @integration (agent) Exercise real ToolHost reads or writes under an existing session grant and an existing persistent grant -> The ordinary host continues to succeed. The guest requires an answer and produces no effect without one. On macOS, the real file-read fixture accepted the owner’s session and persistent grants on their respective files. A separate guest on the same checked directory got permission-required for both.
- [x] 1.2 @integration (agent) Answer actual guest requests once, session, always and deny, checking effects and both stores -> Only a matching once response allows one invocation. No guest grant remains. The actual approval channel received each request. Only once returned the file content. Deny refused, and attempts at session and always left permission required. The guest retained zero grants of either kind and the owner retained both.
- [x] 1.3 @unit (agent) Compare rule decisions, default behavior and changed bindings -> Guest checks preserve explicit allows, denials and effective defaults while rejecting a mismatched configuration. The unconfigured read and configured allow both ran. Deny refused. A foreign directory and a changed shell policy were each rejected.

- [x] 1.4 @eval (agent) Run the same deterministic model-proposed file call against both authority profiles and inspect only its typed outcome and temporary file -> The same ask is approved for the owner, held for the guest, permitted once after a response and held again on its next attempt. The deterministic `file_read` call entered `ToolHost::execute_for_actor` with identical arguments under each service. A guest was held before the answer and again immediately after using it once. Only the result classification and presence or absence of the synthetic file sentinel were inspected.

## 2. Regression checks

- [x] 2.1 @regression (agent) Run connector permission regression cases, host and Windows-target lint, format and documentation checks -> Existing behavior and unchanged construction stay green. All 13 connector permission cases passed on macOS, including both guest cases. Both service constructors compiled cleanly under strict host and Windows-target Clippy. Formatting, tooling, the documentation build and link and content checks passed. No real credentials or external messages were used. Hosted native checks and coverage remain in CI.

# Verification

## 1. Early validation and delivery [critical]

- [x] 1.1 @e2e (agent) Submit invalid, missing, external and oversized schema files -> On macOS an isolated CLI rejected missing, malformed, unsupported, external and oversized input before configured authority. The offline unit checks passed as well.
- [x] 1.2 @e2e (agent) Check matching, wrong, unparseable and missing answers across Run formats -> The loopback provider and explicit Run exercised success, mismatch, invalid JSON and missing answers in text, JSON and streaming formats. Status, withheld plain output and machine verdicts matched.
- [x] 1.3 @integration (agent) Check longer answers, cancellation and failed output -> The long-answer fixture passed before bounded display. Delivery tests retained 130 on interruption and 141 on broken output during a mismatch.

## 2. Speaking and retry [critical]

- [x] 2.1 @integration (agent) Inspect qualifying and instruction-only requests plus recovery and exhaustion -> Measured subscription requests and the loopback speaking fixtures passed. Only the answering part received the constraint, corrections preserved tool effects and the exhausted attempt settled once.
- [x] 2.2 @e2e (agent) Retry IDs with identical and changed schemas -> A corrected answer replayed without another request or tool effect. A changed schema on the same turn returned status 2.
- [x] 2.4 @eval (agent) Exercise a failed first answer followed by correction -> The loopback provider saw an unchanged speaker instruction with a schema mismatch on the retry and no available tools. Other peers never received the schema. Only the corrected integer reached the terminal output and replay.
- [x] 2.3 @regression (agent) Run existing headless cases, mode regression tests and documentation checks -> The focused macOS run passed 7 connector tests, 17 runtime tests including all four mode baselines, 16 headless unit tests and 11 headless subprocess cases. The docs site checks and source formatting passed. Native Windows, Linux and merged coverage remain CI work.

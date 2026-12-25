# Verification

## 1. Project evidence [critical]

- [x] 1.1 @runtime (agent) read multiple pages of agent and neighboring state, then change main and inspect selected details -> Pass. The real local owner returned a first page of 256 null entries including unrelated and malformed subkeys. A later page exposed the earlier binding and settlement despite concurrent replacement. Detail stayed on the captured revision. UTF-8 neighbor keys, malformed proof, a source larger than the small page target and rows beyond the private frame exercised exact bounds.
- [x] 1.2 @integration (agent) call through a real private owner and challenge scope, handle, candidate, projection and cursor checks -> Pass. An initial fixture write without a driver was correctly refused. The revised fixture acquired a project driver and created the session before writing. Its separate reader saw the binding without the private label. Wrong scope, foreign attachment, candidate, closed cut and cursor substitution failed.

## 2. Delivery [critical]

- [x] 2.1 @integration (agent) refresh the 2.17 contract snapshot once and rerun the pinned suite without recording -> Pass. One recording run advanced the pin from 2.16 to 2.17 and added only the read operation and its sample. The first non-recording run caught a missing entry in the separate operation-classification fixture. After adding it, the full selection of 12 state-cut and private-contract checks passed twice without recording.
- [x] 2.2 @regression (agent) run package formatting, lint and typechecks, strict validation, archive and managed drift checks -> Pass on macOS. Formatting, memory Clippy on the host and Windows target, memory typecheck, docs build and local content/link checks passed. Strict validation, archive and managed drift are the remaining delivery gate. Native Linux/Windows and instrumented coverage are reserved for CI. No live account was involved.

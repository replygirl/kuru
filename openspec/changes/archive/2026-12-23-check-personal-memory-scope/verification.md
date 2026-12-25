# Verification

## 1. Scope isolation [critical]

- [x] 1.1 @integration (agent) A personal note and named store are checked against their exact scope, mode and owner. A personal request cannot be admitted as a project session. -> All 156 core tests passed on macOS. The new scope cases check four modes, three layouts, equal digests, stable personal names, foreign owners, invalid names and rejected private-history grants.
- [x] 1.2 @regression (agent) Existing built-in layout and project-policy checks retain their wire and context baselines. -> The full core suite above passed unchanged project layout, visibility, policy and built-in prompt checks.

## 2. Identity ownership [critical]

- [x] 2.1 @integration (agent) Concurrent first use produces one durable marker and unrelated private roots remain distinct. Passive inspection produces no child state. -> All three real private-directory tests passed in the prepared memory library on macOS. Two concurrent callers agreed, passive discovery created nothing and a second data root opened a different identity.
- [x] 2.2 @integration (agent) A missing, ambiguous, malformed or mismatched identity beside retained records refuses before storage. Replaced roots and links cannot substitute another identity. -> The same tests observed each typed refusal with prior contents intact, including an oversized marker, alternate private marker, missing record, extra entry, link, exposed permissions and replaced directory. No engine or project memory appeared.

## 3. Repository quality

- [x] 3.1 @regression (agent) Format, scoped host and Windows lint, type checks, repository invariants, strict Cospec and documentation checks. -> Strict Cospec validation and the apply gate passed before implementation. Core and memory host lint and type checks, memory Windows target lint, format, repository checks, managed Cospec and docs build, links and content checks passed locally. Native Windows and Linux execution and workspace coverage remain with CI.

# Tasks

## 1. Native request format

- [x] 1.1 Add isolated HTTP regressions for each adapter and observe both missing formats before changing production code.
- [x] 1.2 Bind native answer support to the selected model's advertised facts in both request builders. Verify exact schema and byte accounting, separate tool flags, fallbacks and refusal behavior at the HTTP boundary, and document the rules in the protocol reference.

## 2. Headless operation

- [x] 2.1 Add a real CLI test for discovery, constrained requests and final local validation with fake credentials, and explain selection in the command reference.
- [x] 2.2 Verify the combined headless and connector tests, focused static checks, repository guards and docs. The archive commit follows this one.

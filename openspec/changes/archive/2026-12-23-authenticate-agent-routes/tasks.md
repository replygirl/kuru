# Tasks

## 1. Bind authority

- [x] 1.1 Validate optional header references in configuration and schema, include their complete provenance in trust and permission contexts and cover legacy and changed routes with isolated fixtures.

## 2. Negotiate before sending

- [x] 2.1 Implement bounded, public card checking, alias-only header resolution and safe response projection. Verify compatible and incompatible agents, refusals and credential reflection with local HTTP fixtures.
- [x] 2.2 Wire approval before negotiation and distinguish card refusal from possible message dispatch. Project fixed ingress failures. Exercise permission, cancellation, error and replay boundaries in runtime tests.

## 3. Real applications and delivery

- [x] 3.1 Prove authenticated, missing and wrong credential behavior with an isolated local Kuru server and outbound client. Check observable output, logs and retained state.
- [x] 3.2 Document setup, compatibility and limits. Run focused quality checks, strict validation, archive and managed verification.

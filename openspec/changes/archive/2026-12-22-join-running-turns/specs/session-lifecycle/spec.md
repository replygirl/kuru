# Spec Delta

## ADDED Requirements

### Requirement: Ordered additions on a pending public turn

The checked session checkpoint SHALL attach each accepted message to the exact pending node before any model request carries it. Record the original text and request boundary once in order, independently of initial or continuation admission. Preserve earlier markers, speaker, settlement, private rewrite provenance and the existing retry identity. Keep older records readable. Older readers MUST refuse an unsupported format intact.

#### Scenario: Acknowledgement and replay
- **WHEN** an accepted checkpoint is retried, cancelled, loses its reply or the turn later fails
- **THEN** the message is never added again or automatically sent as fresh input. Unproved outcomes remain explicit. Unsent messages are recoverable.

#### Scenario: Reopen and copy
- **WHEN** a completed turn with additions is resumed, forked, exported or retried exactly
- **THEN** the public addition appears at its original place in that turn, labelled as added. No second prompt admission, provider request or tool call is needed to replay a completed answer.

#### Scenario: Mixed revisions
- **WHEN** one session holds ordinary records beside turns with additions
- **THEN** ordinary records retain their original encoding. A reader that understands only the old format cannot read and silently replace a turn containing additions.

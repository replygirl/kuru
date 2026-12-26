# Spec Delta

## ADDED Requirements

### Requirement: Opt in to local voice for one receiver

Gateway voice SHALL be disabled by default. A foreground run may accept voice messages alone alongside text, or additionally read public replies aloud. It MUST identify the installed speech source, preserve the conversation's normal permissions and use only the selected messaging destination.

#### Scenario: A permitted recording

- **WHEN** the operator enables input and an authorized sender delivers a supported recording
- **THEN** Kuru decodes and transcribes in memory with the installed engine and submits the text through ordinary admission
- **AND** recorded audio is absent from durable state, provider requests, exports and logs

#### Scenario: Refuse unrequested work

- **WHEN** voice is off, a sender lacks access or an approval is pending
- **THEN** a recording cannot trigger a download for transcription, a new turn or an approval
- **AND** neither a caption nor a transcript qualifies as a typed approval

#### Scenario: Send an audible public answer

- **WHEN** spoken replies are enabled and Kuru has sent the complete settled public text
- **THEN** it may send one bounded local reading identified by speaker after rechecking the same destination
- **AND** private state, questions awaiting approval and replayed or shortened responses are never read aloud

#### Scenario: Media fails

- **WHEN** decoding, speech processing or delivery fails or is cancelled
- **THEN** no partial media is used as input or uploaded as a reply
- **AND** readable answers remain available without replaying a turn or resending uncertain audio

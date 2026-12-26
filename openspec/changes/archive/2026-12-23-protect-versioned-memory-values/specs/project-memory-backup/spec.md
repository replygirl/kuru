# Spec Delta

## ADDED Requirements

### Requirement: Protected native images

A sealed project's native backup SHALL carry the wrapped store key and public key identity with the checked image. Verification and restore MUST resolve that identity independently, retain sealing through remap and keep protected text out of temporary images. Receipts MUST contain no recovery material.

#### Scenario: Independent recovery
- **WHEN** the backup is verified and restored to an absent project in another directory using recovery
- **THEN** its checked history reopens and the restored project stays sealed under the recorded key

#### Scenario: Wrong recovery
- **WHEN** verification cannot authenticate the recorded descriptor
- **THEN** no project is published and no plaintext copy is made

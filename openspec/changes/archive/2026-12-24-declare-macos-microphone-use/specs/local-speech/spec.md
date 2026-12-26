## ADDED Requirements

### Requirement: macOS recording purpose and authority

The macOS binary SHALL embed a microphone usage description. Its hardened runtime release signature SHALL grant audio input without authorizing background capture or additional unrelated resources.

#### Scenario: Prepare the signed command

- **WHEN** the macOS application is linked and signed for a release
- **THEN** the application contains the description for explicit dictation and the hardened runtime signature carries the audio-input entitlement while retaining the existing publisher checks

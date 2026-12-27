## ADDED Requirements

### Requirement: Installed offline speech check

Kuru SHALL provide an explicit check for its embedded recognition model and synthesis support and display the corresponding notices. Both operations SHALL be available without workspace trust, a microphone, a speaker, an account, a configured provider or network access.

#### Scenario: Check a new installation

- **WHEN** the person runs the voice check before configuring Kuru
- **THEN** the application verifies and loads the embedded model and reports the local sources without playing or storing a recording

#### Scenario: Inspect bundled licences

- **WHEN** the person requests voice licences
- **THEN** the application shows the notices for recognition, synthesis and the bundled model

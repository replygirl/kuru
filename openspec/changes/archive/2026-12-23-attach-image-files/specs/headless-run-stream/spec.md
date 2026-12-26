## ADDED Requirements

### Requirement: Attach images to explicit one-shot input

An explicit run SHALL accept repeated `--image PATH` options after the normal bounded text intake, with the same checked local capture as the terminal. The one-shot route SHALL never grant itself access. It SHALL bind ordered contents to exact retry, report reductions outside answer bytes and refuse invalid input or unmet permissions without issuing an inference request.

#### Scenario: Repeated flags and exact retry

- **WHEN** a caller submits a question with two files and repeats that input under the same session and turn ID
- **THEN** the first request carries both actual images in order, the exact retry reuses its output and changed input is refused

#### Scenario: A foreground choice is required

- **WHEN** preparing a selected image requires a person to approve file access
- **THEN** Kuru returns a structured permission-required denial and leaves answer output empty

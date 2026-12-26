# Spec Delta

## ADDED Requirements

### Requirement: Explicit audio stream lifetime

The platform SHALL acquire input or output only on an explicit call, preserve the requested direction and release the device and callbacks when a stream is finished or dropped.

#### Scenario: Bounded recording
- **WHEN** input reaches the recording limit
- **THEN** the owner SHALL receive at most that many samples in order and observe completion
- **AND** silent input SHALL count as progress

#### Scenario: Playback ends
- **WHEN** an output buffer extends beyond the final sample
- **THEN** it SHALL contain only silence beyond the audio
- **AND** a caller SHALL be able to interrupt playback before its natural end

### Requirement: Device failure reporting

The platform SHALL keep audio in memory and return a fixed failure on refused access, loss or stalled callbacks. It SHALL NOT substitute a silent device on a production path.

#### Scenario: Loss or refusal
- **WHEN** acquisition is refused or the device stops making progress
- **THEN** a caller SHALL be able to report the failure without revealing operating system details or submitting an incomplete recording

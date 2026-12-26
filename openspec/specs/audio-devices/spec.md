# audio-devices Specification

## Purpose

Provide bounded microphone input and speaker output behind a safe, cancellable native device boundary. Device acquisition is explicit and live streams report loss of progress.

## Requirements

### Requirement: Explicit audio stream lifetime

The platform SHALL acquire input or output only on an explicit call, preserve the requested direction and release the device and callbacks when a stream is finished or dropped. A failed initialization SHALL release the capture allocation or playback samples even if the backend retains its callback.

#### Scenario: Bounded recording
- **WHEN** input reaches the recording limit
- **THEN** the owner SHALL receive at most that many samples in order and observe completion
- **AND** silent input SHALL count as progress

#### Scenario: Playback ends
- **WHEN** an output buffer extends beyond the final sample
- **THEN** it SHALL contain only silence beyond the audio
- **AND** a caller SHALL be able to interrupt playback before its natural end

#### Scenario: Initialization fails after callback registration
- **WHEN** the backend rejects the requested device during initialization
- **THEN** no recording or reserved capture buffer SHALL remain owned by the callback

### Requirement: Device failure reporting

The platform SHALL keep audio in memory and return a fixed failure when the backend reports refused access, loss or stalled callbacks. It SHALL NOT substitute a silent device on a production path.

#### Scenario: Loss or refusal
- **WHEN** the backend reports a refusal or the device stops making progress
- **THEN** a caller SHALL be able to report the failure without revealing operating system details or submitting an incomplete recording

#### Scenario: Silent capture
- **WHEN** the backend delivers silent frames without a permission error
- **THEN** the stream SHALL make progress without inferring permission status
- **AND** the caller SHALL be able to check for an empty signal before using a recording

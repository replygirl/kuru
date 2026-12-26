## ADDED Requirements

### Requirement: Prepare one complete voice reply

Given an explicit voice and public text, the speech connector SHALL render one bounded PCM WAV in memory. It SHALL use the same passage boundaries as local playback and reject cancellation, empty content or excess size without delivering a partial response.

#### Scenario: Complete reply

- **WHEN** the caller submits multiple passages within the recording limit
- **THEN** one WAV contains every passage in order and the existing decoder accepts it without metadata

#### Scenario: No usable complete recording

- **WHEN** rendering is cancelled, fails or would exceed the byte limit including the header
- **THEN** no attachment is returned and another speech source is never invoked

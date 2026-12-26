# Spec Delta

## ADDED Requirements

### Requirement: Explicit local recognition

The connector SHALL accept only bounded mono recordings and an exact verified local model. It SHALL keep audio and text in memory and SHALL NOT access a provider, microphone, permission choice or conversation.

#### Scenario: A recording and a valid model
- **WHEN** the caller supplies a supported clip and the pinned model
- **THEN** the connector SHALL return a bounded transcript without persisting the clip or dispatching a turn

#### Scenario: Invalid input or cancellation
- **WHEN** the clip is silent, empty or oversized, the model is unavailable or damaged, or the caller cancels
- **THEN** the connector SHALL return an actionable failure without a partial transcript or a new source

### Requirement: Local speech synthesis

The connector SHALL synthesize only a caller-supplied bounded passage under an explicit local voice and stop producing output after cancellation.

#### Scenario: Distinct voices
- **WHEN** the caller supplies the same short text to each voice
- **THEN** each SHALL return bounded non-silent audio and the two results SHALL be distinct

#### Scenario: Cancelled playback
- **WHEN** cancellation is observed before completion
- **THEN** the caller SHALL receive no additional speech from that operation

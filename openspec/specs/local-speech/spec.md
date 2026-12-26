# local-speech Specification

## Purpose

Translate bounded speech recordings to draft text and public passages to speech using verified local engines. Keep device access, network activity and turn submission outside these processors.

## Requirements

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

### Requirement: Installed offline speech check

Kuru SHALL provide an explicit check for its embedded recognition model and synthesis support and display the corresponding notices. Both operations SHALL be available without workspace trust, a microphone, a speaker, an account, a configured provider or network access.

#### Scenario: Check a new installation

- **WHEN** the person runs the voice check before configuring Kuru
- **THEN** the application verifies and loads the embedded model and reports the local sources without playing or storing a recording

#### Scenario: Inspect bundled licences

- **WHEN** the person requests voice licences
- **THEN** the application shows the notices for recognition, synthesis and the bundled model

### Requirement: Decode a bounded voice attachment in memory

The speech connector SHALL normalize an explicitly supplied supported voice recording to the existing mono signal without retaining its metadata, invoking an external decoder, contacting a service or using a device.

#### Scenario: A channel hands over a supported voice recording
- **WHEN** the message contains one supported voice track within the compressed and decoded limits
- **THEN** Kuru SHALL produce bounded 16 kHz mono samples for the ordinary recognition interface without storing the attachment

#### Scenario: Unsafe or ambiguous media
- **WHEN** the input is too large, invalid, unsupported or ambiguous, or exceeds the duration, channel or rate limits while decoding
- **THEN** Kuru SHALL refuse the recording without a partial result, logging attachment data or automatically sending it elsewhere

### Requirement: macOS recording purpose and authority

The macOS binary SHALL embed a microphone usage description. Its hardened runtime release signature SHALL grant audio input without authorizing background capture or additional unrelated resources.

#### Scenario: Prepare the signed command

- **WHEN** the macOS application is linked and signed for a release
- **THEN** the application contains the description for explicit dictation and the hardened runtime signature carries the audio-input entitlement while retaining the existing publisher checks

### Requirement: Explicit terminal dictation

The terminal SHALL start with devices off. Only a deliberate start in an available composer after selecting a source MAY open capture. The terminal SHALL show the source and active state. A stopped recording SHALL produce only an editable draft through the selected recognizer. The terminal MUST discard interrupted input. A recorded phrase MUST NOT send a request, execute a command or supply a permission, review or elicitation answer.

#### Scenario: Dictate then edit

- **WHEN** a user selects local or signed-in recognition, starts capture and ends it explicitly
- **THEN** the resulting text is inserted in the composer, remains editable and uses the ordinary input path only on explicit submission

#### Scenario: Interruption or loss of authority

- **WHEN** capture or recognition is cancelled, a choice takes priority, the selected account changes or the device fails
- **THEN** no stale draft is inserted, no alternate service is tried and typed input remains available

#### Scenario: Pointer activity during dictation

- **WHEN** pointer motion or scrolling leaves the composer available during recording or transcription
- **THEN** dictation SHALL continue
- **AND** editing the draft, leaving the composer or losing focus SHALL still cancel it

### Requirement: Interruptible public playback

After explicit opt-in the terminal SHALL speak only newly settled public answers displayed from a successful turn, identifying each speaker in order. It MUST leave the transcript available, show playback state and silence playback on stop, interruption, starting a recording or leaving the terminal.

#### Scenario: Several replies arrive

- **WHEN** a completed turn displays multiple public replies with private work interleaved
- **THEN** the active playback receives the public replies in order with speaker identity and excludes all private work and hidden detail

#### Scenario: Stop or disable playback

- **WHEN** a user stops playback, starts capture or disables speech
- **THEN** no further passage from that reply plays and the ordinary transcript and composer remain usable

#### Scenario: The displayed playback stop action

- **WHEN** playback is active and a user presses the configured cancel key
- **THEN** the terminal SHALL stop speech without cancelling another turn, answering a question or dismissing a review with that press

#### Scenario: A reply settles while playback cannot start

- **WHEN** a public reply is queued while the terminal lacks focus or a modal panel is open
- **THEN** pending speech SHALL wait within the existing queue bound until focus returns and the panel closes
- **AND** loss of focus during playback SHALL still stop the active operation

#### Scenario: A terminal handoff

- **WHEN** the terminal is handed to an external editor
- **THEN** Kuru MUST finish stopping speech before releasing the input and display

### Requirement: Prepare one complete voice reply

Given an explicit voice and public text, the speech connector SHALL render one bounded PCM WAV in memory. It SHALL use the same passage boundaries as local playback and reject cancellation, empty content or excess size without delivering a partial response.

#### Scenario: Complete reply

- **WHEN** the caller submits multiple passages within the recording limit
- **THEN** one WAV contains every passage in order and the existing decoder accepts it without metadata

#### Scenario: No usable complete recording

- **WHEN** rendering is cancelled, fails or would exceed the byte limit including the header
- **THEN** no attachment is returned and another speech source is never invoked

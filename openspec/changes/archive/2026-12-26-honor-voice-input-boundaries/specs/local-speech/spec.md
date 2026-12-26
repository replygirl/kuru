## MODIFIED Requirements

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

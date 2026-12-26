## ADDED Requirements

### Requirement: Polyvagal responds to the current task

The Polyvagal mode SHALL start an ordinary discussion with up to two eligible peers. An explicit task cue or a current check can adjust the influence of current bids. The runtime MUST preserve original evidence, keep the same authority and checks, admit any later peer within the existing budget and drop the temporary weighting at turn end.

#### Scenario: A blocked repair gets a successful check

- **WHEN** a current authorized check fails before the answer and a later check succeeds
- **THEN** Conservation can join on the failure and Connection can enter on recovery under the ordinary admission rules
- **AND** the public voice can change before answering without copying a private result to peers

#### Scenario: A person gives a short instruction

- **WHEN** the request is an exact supported single action
- **THEN** one voice can act without asking the others for preliminary drafts
- **AND** a mention inside a longer request confers no such shortcut

#### Scenario: No new evidence

- **WHEN** a part reports a claimed success or a new request follows a previous task cue
- **THEN** the claim or prior cue alone cannot stand in for a fresh observed check
- **AND** a request to reduce work does not lower authorization or verification requirements

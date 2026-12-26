# Spec Delta

## ADDED Requirements

### Requirement: One live delivery

The checked local driver SHALL execute an admitted channel message as an ordinary turn only while its mapped session is idle. The authenticated receiver MUST have a dedicated path into the same driver without gaining a normal observer, prompt controls, review delegation or instruction authority.

#### Scenario: A public or local control client attempts channel admission

- **WHEN** a client tries to supply a channel request over the original control stream or a normal attachment
- **THEN** it cannot inject a delivery, impersonate a sender or acquire channel review authority.

#### Scenario: An idle terminal receives an authorized message

- **WHEN** the local session driver takes a checked delivery
- **THEN** retain the session, run literal text and approved attachments through the ordinary budget, hook, permission and journal checks and show the turn to the person
- **AND** preserve any composer draft and keep channel messages out of local history and question input.

#### Scenario: Concurrent work

- **WHEN** the mapped owner is running a turn, changing sessions or has waiting input
- **THEN** refuse the delivery without steering, jumping the queue or starting another driver.

#### Scenario: Receiver loss

- **WHEN** the receiver leaves while an answer is pending
- **THEN** stop the delivery, close its question and leave the owner's session and authority intact
- **AND** preserve recovery obligations for any previously attempted effects.

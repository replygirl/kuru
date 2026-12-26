## ADDED Requirements

### Requirement: Dream steps wait without blocking

A dream step SHALL wait for ordinary requests that are already running. A step that is only waiting MUST NOT delay or refuse any other request. An owner MUST refuse a step at once while a backup is running. The wait MUST end when the step's client disconnects or the dream is cancelled, and nothing of it may remain on the owner. While a coordinator is at work, an ordinary open of either store MUST attach without settling that coordinator's decision, and the owner alone decides what to refuse.

#### Scenario: Another session works while a step waits

- **WHEN** a dream step waits for a running request and another session reads or writes
- **THEN** that session's requests are admitted
- **AND** the step proceeds once no request is running.

#### Scenario: A backup is running

- **WHEN** a dream step is attempted during a backup
- **THEN** the step is refused at once, both stores stay unchanged and other sessions keep working
- **AND** cancelling the dream settles without waiting for the backup.

#### Scenario: The coordinator leaves

- **WHEN** the client of a waiting step disconnects or gives up
- **THEN** the owner ends the wait, and later requests and steps are unaffected.

#### Scenario: A session opens a store while a step waits

- **WHEN** another session opens the project's or the personal store while a dream step waits
- **THEN** the open succeeds, and its requests are admitted until that owner is prepared
- **AND** an open that finds a decision without a live coordinator still settles it first.

#### Scenario: The dream is cancelled

- **WHEN** a dream is cancelled while one of its steps waits for a running request
- **THEN** publication ends without waiting for that request, and both owners are settled as cancelled.

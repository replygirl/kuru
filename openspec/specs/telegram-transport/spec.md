# telegram-transport Specification

## Purpose
Define how Kuru authenticates a Telegram bot, retrieves updates, checks replies and transfers bounded media without exposing credentials or repeating uncertain sends.

## Requirements

### Requirement: Outbound bot transport

The gateway SHALL authenticate a Telegram bot through a fixed secure API origin, return bounded batches of updates to the caller and keep platform credentials and payloads out of errors. It MUST NOT bind a public listener or follow redirects.

#### Scenario: Authenticate and poll

- **WHEN** a valid token reaches the connected client
- **THEN** use the verified installation and request message updates with a positive long-poll wait
- **AND** expose sufficient progress to acknowledge the last processed update without advancing past unfinished work.

#### Scenario: Corrupt envelope, timeout or redirect

- **WHEN** a response is oversized, malformed, incomplete or asks the client to change origin
- **THEN** return a bounded failure without raw URLs, secrets or remote text
- **AND** do not issue an implicit replacement request.

#### Scenario: Redelivery or unrelated update

- **WHEN** a previously seen delivery returns, or an unrelated update shares the batch
- **THEN** preserve the original message identity and time for reconciliation
- **AND** let the caller progress over an unrelated update without inventing a message.

### Requirement: Exact replies and media

A transport send MUST identify its expected installation, conversation and topic. It SHALL expose rejection, rate limits and ambiguity to the caller. Fetching a file MUST require a separate explicit operation and enforce both announced and observed size limits.

#### Scenario: Text delivery

- **WHEN** a reply has more than one part
- **THEN** submit each allowed part to the same room and topic in order
- **AND** stop at the first failed part without silently replaying a possibly accepted send.

#### Scenario: Authorized input

- **WHEN** a caller requests a media reference
- **THEN** resolve its Telegram file information under the authenticated bot origin
- **AND** refuse a mismatched reference, unsafe path, redirect or excess body before exposing bytes to the caller.

#### Scenario: Optional audio

- **WHEN** the caller explicitly supplies bounded reply audio for an authorized conversation
- **THEN** upload only those bytes under a fixed neutral filename to that destination
- **AND** accept success only on a matching acknowledgement.

### Requirement: Ordered confirmation during follow-up input

The Telegram inbox SHALL confirm only the contiguous prefix of explicitly settled updates. It MUST admit later input within the bounded page while an earlier delivery waits, without acknowledging either past a gap. A new receiver SHALL begin without a stored offset.

#### Scenario: Approval while a message waits

- **WHEN** a poll repeats the outstanding delivery followed by a new update
- **THEN** return the new update once and require its explicit settlement
- **AND** never advance past the outstanding delivery before both settle.

#### Scenario: Full, stale or inconsistent window

- **WHEN** the page fills, a confirmation is out of order or the repeated prefix differs
- **THEN** expose the blocked or invalid operation without losing an unsettled update
- **AND** discard unsafe offsets before processing a changed sequence.

#### Scenario: Changed numbering or outage

- **WHEN** polling starts, an empty page confirms a batch, the clock moves backward or a confirmation offset ages a full day
- **THEN** use zero for the next poll so a lower new sequence remains available
- **AND** a failed poll cannot progress the confirmed prefix.

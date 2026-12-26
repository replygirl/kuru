# messaging-service Specification

## Purpose
Define how an explicitly started receiver admits paired messages, obtains a one-use decision and delivers a public reply in the selected session.

## Requirements

### Requirement: Explicit foreground operation

Kuru SHALL start a messaging connection only at the person's request and report its state without credentials or message text. It MUST keep status available when platform authentication fails and settle accepted work before releasing ownership on a normal stop.

#### Scenario: Connection interrupted or rejected

- **WHEN** Telegram stops responding or rejects the bot
- **THEN** report a degraded or stopped adapter with a bounded local explanation
- **AND** preserve account settings, avoid immediate retry loops and never bind a public listener.

#### Scenario: A lower update ID after inactivity

- **WHEN** a receiver starts, finishes a batch with an empty page or reconnects after the confirmation offset has expired
- **THEN** poll Telegram from zero so a new message with a lower ID remains available
- **AND** advance the offset only for settled updates.

#### Scenario: Selected local user

- **WHEN** a receiver starts for one local user
- **THEN** use only that user's settings, credentials, access records and project stores
- **AND** leave every other user's receiver status and records unchanged.

#### Scenario: Stopped during a review

- **WHEN** the operator stops the receiver while a tool question waits for an answer
- **THEN** stop without waiting for the answer or running the tool
- **AND** leave the message unconfirmed and never dispatch it as a new turn after a restart.

#### Scenario: Interrupted launch

- **WHEN** the process stops or another process tries to take over the same installation
- **THEN** at most one receiver owns the connection
- **AND** a stale status record cannot make a stopped gateway appear live.

### Requirement: One checked route

The gateway SHALL recognize the account, room, group address and approved workspace before starting a turn. It MUST acknowledge a notice before the first message is stored. An existing binding MUST never silently move to a new session, even if the original checkout, session or platform is unavailable.

#### Scenario: Unpaired or unrelated event

- **WHEN** an unknown human writes directly or addresses the bot in an enabled group
- **THEN** offer at most the locally usable pairing code and no conversation content
- **AND** ignore other group traffic without opening project memory.

#### Scenario: Disclosure

- **WHEN** an authorized sender uses a room for the first time
- **THEN** inform them about retention, platform visibility and any group audience before dispatch
- **AND** require evidence of successful delivery, without asking for consent a second time.

#### Scenario: Selected destination

- **WHEN** an eligible message reaches a binding
- **THEN** validate the retained workspace and its manifest, check the exact session and use the existing control driver
- **AND** refuse to displace an active claim or use a different account's private conversation.

#### Scenario: A replacement installation receives the same account ID

- **WHEN** a new installation sees an account and conversation whose IDs match a prior installation
- **THEN** keep its pairings, project access, grant lookup, invitations and history independent
- **AND** reject answers to requests issued on the other installation.

#### Scenario: Lost outcome

- **WHEN** a platform event repeats after an accepted tool effect or uncertain reply
- **THEN** reconcile the original delivery and session using durable evidence
- **AND** do not repeat an accepted effect, assume an uncertain send succeeded or turn it into a different conversation.

### Requirement: Scoped remote participation

The gateway MUST enforce existing launch, permission and tool policies. It SHALL route a pending ask only to an authorized reviewer for the same installation and workspace. It MUST restrict settled output to the public response and local outcome labels.

#### Scenario: Ownership determines grant lookup

- **WHEN** the person and a separate account submit the same tool request in a reviewed workspace
- **THEN** preserve matching saved grants for the person and skip them for the other account
- **AND** keep allow and deny rules in force for both.

#### Scenario: Single named answer

- **WHEN** a configured approver answers from their direct conversation using the exact pending request ID
- **THEN** allow once or deny only that live request
- **AND** ignore a stale, wrong-room, persistent or unauthorized answer and withhold instruction reviews.

#### Scenario: Unavailable reviewer

- **WHEN** an applicable ask has no eligible reviewer or cannot be presented completely
- **THEN** return a permission-required outcome with no external effect or grant.

#### Scenario: Message and media

- **WHEN** a permitted sender provides text, an eligible image or an unsupported voice recording
- **THEN** treat text literally, prepare the image under the normal image policy or explain the unavailable feature
- **AND** never expose private deliberation, credentials or internal error strings to a platform.

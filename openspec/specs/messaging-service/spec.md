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

### Requirement: Independent channel operation

The receiver SHALL operate each configured adapter independently under the selected local user and route Discord messages through the same access, session, reply and one-use permission checks as Telegram. A piped credential SHALL select only the named account. Separate statuses SHALL describe each adapter without exposing platform payloads or secrets.

#### Scenario: Credentials unavailable

- **WHEN** one account is absent, rejected or temporarily offline
- **THEN** the other configured adapter continues accepting authorized turns
- **AND** local status identifies the affected adapter, its state and a bounded reason.

#### Scenario: Single piped account

- **WHEN** a person supplies one credential on standard input
- **THEN** only that named adapter is contacted and no native credential is read or changed.

#### Scenario: Verified Discord delivery

- **WHEN** a paired sender uses a verified direct room or explicitly addresses the bot in an enabled channel
- **THEN** the service delivers the disclosure before storing that sender's first turn and returns only public content to the originating room
- **AND** an unknown, unaddressed or disabled sender starts no turn and receives at most a pairing code.

#### Scenario: Review and replay

- **WHEN** Discord delivers a message again after a reply or disconnect
- **THEN** Kuru can return an exact completed answer with the original source without repeating the turn or its effects
- **AND** an uncertain turn stays blocked while only a fresh exact response from a still-authorized direct approver can settle a pending question.

#### Scenario: Stop

- **WHEN** the person interrupts the service during an exchange or review
- **THEN** all selected connections unwind and settle work under the same retained receiver lock
- **AND** stopped processes leave no live status or new approval grant.

### Requirement: Authenticated Slack delivery

The receiver SHALL use an authenticated outbound Socket Mode connection for Slack. It MUST admit an event only for the connected app and the bot's verified workspace and identity. The same pairing, disclosure, one-use review, session and public reply rules apply to this connection.

#### Scenario: Different installation

- **WHEN** an envelope is for another app, team or installation, or lacks proof of the bot authorization
- **THEN** it supplies no message to the runtime, starts no turn and receives no reply.

#### Scenario: Receiving traffic under load

- **WHEN** the socket carries envelopes while a turn runs
- **THEN** acknowledge ignored envelopes and messages accepted into a bounded queue while continuing to answer keepalive frames
- **AND** on overflow leave the unaccepted envelope unacknowledged, surface the connection failure and reconnect.

#### Scenario: Authorized sender in a thread

- **WHEN** a paired human sends a direct message or explicitly addresses the bot in a locally enabled Slack conversation
- **THEN** disclose the audience before the first turn and send only the public answer back to the same room and thread
- **AND** ignore unrelated traffic and return at most a pairing code to unknown humans.

#### Scenario: Repeated event

- **WHEN** Slack wraps the same event in a new envelope after the receiver restarts
- **THEN** use the event identity to reconcile the exact completed turn without duplicating a tool effect
- **AND** report uncertainty when delivery cannot be verified.

### Requirement: Slack media destinations

The transport MUST keep app, bot, private file and upload credentials on their own approved requests. Kuru SHALL reject an invalid installation or transfer destination before sending bytes to it.

#### Scenario: Checked transfer

- **WHEN** a permitted sender attaches a supported file or the receiver supplies an authorized audio reply
- **THEN** limit downloads to the verified workspace on Slack's file host, enforce size and completeness, and upload using only the supplied upload ticket
- **AND** confirm the returned file identity for the intended destination before claiming success.

#### Scenario: Untrusted transfer instruction

- **WHEN** an endpoint redirects, points to a different host or supplies an invalid path
- **THEN** send no credential or attachment to that destination and expose no secret in errors.

### Requirement: Opt in to local voice for one receiver

Gateway voice SHALL be disabled by default. A foreground run may accept voice messages alone alongside text, or additionally read public replies aloud. It MUST identify the installed speech source, preserve the conversation's normal permissions and use only the selected messaging destination.

#### Scenario: A permitted recording

- **WHEN** the operator enables input and an authorized sender delivers a supported recording
- **THEN** Kuru decodes and transcribes in memory with the installed engine and submits the text through ordinary admission
- **AND** recorded audio is absent from durable state, provider requests, exports and logs

#### Scenario: Refuse unrequested work

- **WHEN** voice is off, a sender lacks access or an approval is pending
- **THEN** a recording cannot trigger a download for transcription, a new turn or an approval
- **AND** neither a caption nor a transcript qualifies as a typed approval

#### Scenario: Send an audible public answer

- **WHEN** spoken replies are enabled and Kuru has sent the complete settled public text
- **THEN** it may send one bounded local reading identified by speaker after rechecking the same destination
- **AND** private state, questions awaiting approval and replayed or shortened responses are never read aloud

#### Scenario: Media fails

- **WHEN** decoding, speech processing or delivery fails or is cancelled
- **THEN** no partial media is used as input or uploaded as a reply
- **AND** readable answers remain available without replaying a turn or resending uncertain audio

### Requirement: Attach to the mapped session

The receiver SHALL hand an authorized message to the checked local driver of its exact mapped session when present. Both processes MUST verify current workspace and sender authority. Only the public answer and an eligible one-use tool review may travel back. Uncertain admission MUST NOT lead to fallback dispatch.

#### Scenario: Live authority differs

- **WHEN** the reviewed workspace, permission context, sender, session or consent no longer matches at handoff
- **THEN** refuse the delivery before provider work and leave other drivers untouched.

#### Scenario: Grant follows the person

- **WHEN** a tool call matches a grant held by the active driver and the sender is the paired owner
- **THEN** honor the applicable grant while retaining higher priority rules
- **AND** withhold personal memory for a group audience.

#### Scenario: Guest joins a selected session

- **WHEN** a different paired sender invokes the same tool
- **THEN** apply the project rules with neither saved nor session grants and without personal memory
- **AND** offer any unresolved request only to the currently authorized approver for that delivery, once or deny only.

#### Scenario: A previous event reaches an active driver

- **WHEN** the receiver submits an event already reserved in the delivery window
- **THEN** require exact completed journal evidence for the same source, prompt and attachments
- **AND** return no answer on ambiguity and never repeat provider or tool work.

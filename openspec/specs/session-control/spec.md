# session-control Specification

## Purpose
Let authorized local surfaces follow and control one running conversation while the original session driver retains admission, private memory and cleanup.

## Requirements

### Requirement: One local conversation host

A session host SHALL retain the ordinary exclusive driver, workspace preflight and native lease through all admitted work and cleanup. It MUST release the session as soon as the last client has gone and admitted work has settled. The host SHALL expose only a same-user private endpoint authenticated to the project, session and current host generation.

#### Scenario: Attach a local relay
- **WHEN** a client connects through a relay
- **THEN** A relay MUST NOT open memory, claim a driver, start a provider or disclose the endpoint secret in public output. A versioned JSON-RPC handshake SHALL precede further calls and lines MUST be bounded.

#### Scenario: Second surface
- **WHEN** a relay attaches by session identity to a live host and later detaches
- **THEN** the relay observes the selected session and the original driver retains its claim.

#### Scenario: Unrecognized client
- **WHEN** a client uses an incompatible protocol, stale endpoint or invalid secret
- **THEN** no session snapshot or activity is disclosed.

#### Scenario: Last client leaves
- **WHEN** the last client disconnects while a turn is admitted
- **THEN** the host settles that turn through the ordinary runtime path and releases ownership promptly.

### Requirement: Recoverable public observations

A host SHALL expose the same ordered public activity and committed answer to attached clients. It MUST provide bounded snapshots and signal missing events on reconnect or lag. A stalled observer MUST NOT block turn progress, settlement or cleanup. Private inputs, unredacted tool arguments, internal reasoning and authorization data MUST remain outside the observer projection. Observation alone MUST NOT grant mutation or approval privileges.

#### Scenario: Slow or returning client
- **WHEN** an observer misses events or reconnects during a turn
- **THEN** an explicit gap and a current snapshot allow recovery, including the last public committed answer when available.

#### Scenario: Public stream
- **WHEN** a host client admits a normal turn with tools and answer progress
- **THEN** observers see ordered public activity and settlement, with no access to the tool inputs or private actor conversation.

### Requirement: Coordinated surface input

The host SHALL admit at most one turn and order later prompts in one bounded queue. The original surface MAY grant or revoke drive access for an exact connected client. Attached observers MUST NOT self-authorize. Public snapshots MUST identify queued submissions and their origin without revealing draft text. Admission SHALL transfer ownership to the driver until settlement, even on last disconnect. Cancellation MUST name the active turn and MUST preserve an authoritative completed result.

#### Scenario: More than one writer
- **WHEN** two authorized surfaces submit during one running turn
- **THEN** they observe the same order and accepted turns run once in that order.

#### Scenario: Cancellation or failure
- **WHEN** the active turn is interrupted or fails
- **THEN** only each sender receives disposition of its own unsent prompts and a late cancellation cannot interrupt a successor.

#### Scenario: Departure
- **WHEN** an attached writer detaches or loses drive access
- **THEN** its waiting entries leave the queue and an admitted turn continues.

#### Scenario: Added input
- **WHEN** an authorized client names the active turn and adds input
- **THEN** the runtime applies the existing checked request boundary, promoting unconsumed input ahead of the ordinary queue on success and returning it on interruption.

### Requirement: Authorized session reviews

The host SHALL route a tool question or instruction review only to connections authorized for its kind that can display the complete review scope. Drive access and human-presence claims MUST NOT confer review authority. A connection MAY receive single-use authority for one named tool request without access to remembered grants or instruction decisions.

#### Scenario: Settle an offered question
- **WHEN** a review is pending or a reviewer disconnects
- **THEN** The host MUST forward only the first valid answer for each request to its original evaluator channel and tell offered clients it has settled. Absent, incomplete or disconnected review surfaces MUST NOT create a grant or bypass the ordinary permission or trust checks.

#### Scenario: One delegated question
- **WHEN** the original tool reviewer delegates one question to an attached connection
- **THEN** that connection may permit the call once or deny it and cannot grant session or persistent authority, answer a different question or approve a manifest.

#### Scenario: Several answers
- **WHEN** two eligible clients answer the same question
- **THEN** the first valid answer settles it, and both reviewers learn the question has closed without a second effect.

#### Scenario: No reviewer
- **WHEN** no authorized surface can present the complete scope or the last eligible connection leaves
- **THEN** the evaluator reports permission or trust required without granting the request.

#### Scenario: Separate manifest
- **WHEN** a new nested instruction needs trust
- **THEN** only the designated workspace reviewer receives the manifest, with persistence offered only when supported by that review.

### Requirement: Hosted session lifecycle
The host SHALL let its original client list bounded catalog pages and create, resume, rename, remove, restore, fork and close sessions through ordinary runtime authority. A drive grant alone MUST NOT expose catalog contents or permit these changes. Management SHALL refuse to race active work. Selection SHALL retain the project's existing driver, workspace and settled source checks.

#### Scenario: Switch the host to a new conversation
- **WHEN** the original client changes sessions
- **THEN** A session change MUST begin a fresh private attachment generation and public projection. A different client MUST NOT follow the original into another conversation.

#### Scenario: Manage a saved session
- **WHEN** the original client lists sessions, renames an entry, selects another session, removes the previous entry and restores it
- **THEN** the paged catalog reflects the ordinary lifecycle, the restored entry can be resumed and closing preserves it.

#### Scenario: Change the conversation
- **WHEN** the original client creates, resumes or forks to another session while alone
- **THEN** only the newly selected session can be attached through the new endpoint and the client receives its current public snapshot, without carrying prior events or answers.

#### Scenario: Refused management
- **WHEN** an observer or delegated driver attempts a catalog operation, a turn is active, another client is attached during a switch, or the target is unavailable
- **THEN** the host refuses the operation and keeps the current selection and accepted work intact.

### Requirement: Native terminal client
The interactive terminal SHALL be the original client of the session host. The typed and wire clients MUST use the same driver for admission, turn execution, additions, ordering, cancellation, reviews and session changes. Local commands and their private presentation MUST stay local. The terminal SHALL support explicit grants to individual connections, and SHALL restore its console state when detaching.

#### Scenario: A second surface drives a terminal session
- **WHEN** an editor attaches to a terminal session and the person grants it drive access
- **THEN** an admitted prompt from either surface has one turn identity and one answer, the other surface sees its activity and a relay's command-like text is treated as a prompt.

#### Scenario: Retry a stored submission
- **WHEN** the person retries the last local submission from the terminal while a client is attached
- **THEN** both surfaces see that submission's original turn identity, activity and settlement, including when the stored result is reused

#### Scenario: Terminal decisions
- **WHEN** a tool or instruction review occurs in an attached session
- **THEN** the terminal can make all permitted decisions on the complete scope, an ordinary drive grant cannot decide them and stale replies do not reach another request.

#### Scenario: A scope the terminal cannot show in full
- **WHEN** the exact scope of a tool request is too long or too sensitive to display completely
- **THEN** only the terminal is asked, it sees why the scope cannot be remembered, and it can allow that one use or deny it

#### Scenario: Leave the terminal
- **WHEN** the terminal detaches after a prompt is admitted
- **THEN** the host keeps the driver's claim through settlement and remaining connections, closing when no client or accepted work remains.

#### Scenario: Replace a session
- **WHEN** the terminal switches sessions
- **THEN** the local selection and workspace checks still apply, a connected observer cannot follow into a different session and the fresh service projects only the selected conversation.

### Requirement: Restricted channel admission

The in-process host SHALL accept a checked delivery identity and source with one ordinary prompt under an existing session driver. It MUST preserve permission and hook checks, deny unoffered reviews and keep delivery text out of local command expansion and composer history.

#### Scenario: One delivery reaches the same driver twice

- **WHEN** the same delivery arrives with the same conversation, prompt and ordered images after a completed attempt
- **THEN** the driver returns the recorded answer without repeating provider or tool work
- **AND** a changed input or a local request reusing the identified turn cannot substitute for that delivery.

#### Scenario: Plain data from the channel

- **WHEN** a channel prompt starts with a command prefix
- **THEN** the ordinary turn receives the literal text and any supplied image through checked admission
- **AND** it creates no terminal command, local prompt history entry or human question responder.

#### Scenario: One named decision

- **WHEN** this surface has an eligible tool reviewer and an unresolved ask
- **THEN** it can allow that displayed request once or deny it
- **AND** a stale, different, session or persistent decision has no effect, even for a person with drive rights.

#### Scenario: No eligible surface

- **WHEN** no eligible approver can review a tool call or a new instruction requires trust
- **THEN** the evaluator keeps the existing required-review outcome
- **AND** no instruction review reaches the channel.

### Requirement: Interrupted runtime state

A session driver MUST refuse new authority and report an error when interrupted access leaves admission, input or receipt state uncertain. Existing effects MUST retain their recovery obligations. A poisoned lock MAY be recovered only when every intermediate value remains valid, including during cancellation and shutdown.

#### Scenario: Control state becomes uncertain

- **WHEN** a shared driver transition poisons its state
- **THEN** the driver withholds further admission, releases waiting reviews and reports the interrupted state after owned cleanup

#### Scenario: Interrupted tool settlement

- **WHEN** a settlement lacks its exact proposal or admission
- **THEN** no unrelated receipt is consumed and the interrupted batch remains subject to checked recovery

#### Scenario: Replaceable progress

- **WHEN** a failed operation poisons the lock for an individually valid progress snapshot
- **THEN** the driver can still retire the snapshot without unwinding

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

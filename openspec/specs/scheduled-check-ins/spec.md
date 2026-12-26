# scheduled-check-ins Specification

## Purpose
Keep proactive contact under the local user's control. Bind each scheduled message to its chosen conversation, enforce shared daily limits and retain the outcome of every attempt.

## Requirements

### Requirement: A local plan names one sender and one session
A scheduled check-in MUST be off until a local user explicitly chooses an existing disclosed binding, a purpose and a cadence. The plan MUST name exactly one paired sender and the same reviewed installation, conversation, project and session as that binding. A change to any of those coordinates MUST prevent delivery under the old plan.

#### Scenario: A group has several authorized senders
- **GIVEN** two paired senders in the same group use distinct project sessions
- **WHEN** the local user selects the first sender's binding
- **THEN** only that sender's session can supply a check-in
- **AND** enabling another plan for that conversation fails until the first plan is off

#### Scenario: A redirect or revocation intervenes
- **GIVEN** an existing plan has become due
- **WHEN** its binding changes before dispatch
- **THEN** the old plan cannot contact the destination or read the replacement session

### Requirement: Deterministic check-in caps and revocation
A check-in MUST use the selected user's per-conversation and total UTC-day caps across every project. No sender, project setting or generated content can raise a cap or activate an opt-in. Kuru MUST persist counts and timing across restarts, charge before dispatch and check off and cap decisions again before sending.

#### Scenario: Several due intervals pass
- **WHEN** a machine wakes after multiple due times
- **THEN** a single late attempt covers the missed intervals and the next due time is in the future
- **AND** repeated triggers and a backwards clock produce no extra contact

#### Scenario: The owner changes a limit or stops a pending check-in
- **WHEN** a cap falls below the current count, one channel is disabled or all are disabled before dispatch
- **THEN** no further delivery under the affected plan can be charged
- **AND** disabling and re-enabling a conversation does not reset its previous charges

#### Scenario: An authorized sender opts out
- **WHEN** an authorized sender stops check-ins in the conversation
- **THEN** the plan stops for that conversation
- **AND** only an account paired as the person's own may stop all conversations by message

### Requirement: Recoverable check-in receipts
Kuru MUST keep an inspectable attempt outcome for each due check-in, without expiry. Concurrent triggers MUST have only one owner of the current attempt. A missing acknowledgement after a durable send intent MUST remain counted and uncertain, with no automatic replay.

#### Scenario: The process stops before or after dispatch
- **WHEN** another process recovers an unfinished check-in
- **THEN** an interrupted preparation resolves as unsent
- **AND** an intent without a proven outcome resolves as uncertain
- **AND** a previously published receipt remains unchanged

### Requirement: Admit scheduled turns under existing authority

Kuru MUST keep an unattended check-in bound to the selected sender and session. Explicit denial MUST override the delivery grant. A scheduled turn MUST follow ordinary mode, visibility, tool, safety and public projection rules without accepting a reviewer or an attachment.

#### Scenario: Refusal precedes unapproved work

- **GIVEN** the checked opt-in and a matching deny rule
- **WHEN** a driver receives the scheduled purpose
- **THEN** the driver refuses before fresh turn work or a send
- **AND** no config rule grants the authority to opt in

#### Scenario: An unattended check-in needs an approval

- **WHEN** a scheduled turn requests an effect that needs an unanswered approval
- **THEN** the effect stays blocked, including on an attached interactive terminal
- **AND** the sender cannot answer that request

#### Scenario: Peers respond under the selected mode

- **WHEN** an admitted purpose reaches the ordinary turn engine
- **THEN** the selected mode governs speaker selection and safety as on an ordinary channel
- **AND** only the bounded public reply crosses the adapter boundary

### Requirement: Distinguish scheduled contact durably

Kuru MUST identify scheduled origin on public records, exact retry and history displays independently of wording, without reinterpreting earlier messages or leaking delivery identifiers.

#### Scenario: Same external identifier

- **WHEN** ordinary and scheduled traffic have the same channel identifiers
- **THEN** their turn IDs differ
- **AND** a missing or changed source cannot replay a completed check-in journal under an earlier format

#### Scenario: History is reopened

- **WHEN** a person views or exports a session containing scheduled and ordinary turns
- **THEN** the scheduled turn retains its origin alongside the original purpose
- **AND** legacy records retain their original meaning

### Requirement: Inspect and stop contact under the selected local user

The application SHALL read and change check-in settings only within the selected user's checked private storage. Its CLI MUST show limits and plans, support personal limit changes and expose a bounded history. Both local command surfaces MUST allow immediate withdrawal independently of project or messaging availability.

#### Scenario: Two users share a computer

- **WHEN** a person changes limits and turns off every plan for their current user
- **THEN** the app preserves other users' limits, active plans, history and registrations across restart

#### Scenario: The final plan ends

- **WHEN** the person turns off the last plan from the terminal or CLI and scheduler removal fails
- **THEN** the off decision remains effective and the person can retry cleanup without enabling anything

#### Scenario: An authorized channel sends an off request

- **WHEN** a checked participant replies off in the conversation named by a plan
- **THEN** the receiver applies the current sender and room checks before saving the withdrawal and permits off all only from the person's own pairing

### Requirement: Reconcile dispatch under a single local lease

The application MUST preserve the pending outcome and an immutable private receipt for every completed attempt. Only the dispatch lease holder may recover pending work. Queries MUST preserve recorded failures and uncertainty and exclude private prompt content.

#### Scenario: Lost completion

- **WHEN** a dispatcher exits after consuming its send allowance
- **THEN** the next holder preserves the charge and records the interrupted delivery as uncertain without submitting it again

#### Scenario: Lost cleanup

- **WHEN** a previous process published a completed receipt before losing its cleanup reply
- **THEN** the next holder retires pending state only against the identical receipt and refuses inconsistent history

#### Scenario: A sender is still active

- **WHEN** another process reads the pending status, changes limits or turns off the plan
- **THEN** it cannot start a second attempt or convert the live outcome into an interruption

### Requirement: A due turn uses one authorized receiver and driver

An active gateway SHALL service due plans for its authenticated platform through that connection alone. It MUST use the exact named workspace, sender, session and purpose, apply the current deny and configuration gates, and submit a scheduled, text-only turn without a reviewer. A handoff failure MUST NOT permit a new driver as a fallback.

#### Scenario: The active session is attached elsewhere

- **WHEN** a reserved check-in is handed to the current session owner
- **THEN** it rechecks the receiver, reservation, purpose and target under local authority before admitting the exact scheduled turn, and rejects changes, replays, images or any request for a reviewer

#### Scenario: An authorization or project changed

- **WHEN** the workspace requires review, delivery is denied, or the sender was removed after enrollment
- **THEN** no check-in is sent and a private record explains what blocked it

### Requirement: Check-in publication is a single external effect

The dispatch owner SHALL publish only one complete public text response and only after a durable charge. It MUST suppress attempts withdrawn before dispatch, and it MUST never retry an uncertain external send.

#### Scenario: The person stops contact during preparation

- **WHEN** the person withdraws a pending plan while its response is being generated
- **THEN** a subsequent charge refuses contact and the private history shows no successful delivery

#### Scenario: The reply is unsafe to publish

- **WHEN** the turn reports missing approval or denied tools, is incomplete, contains no public answer or would require more than one message
- **THEN** the recipient receives neither a diagnostic nor a partial message

#### Scenario: The send result is lost

- **WHEN** the charged sender cannot establish platform acceptance
- **THEN** history records uncertainty, the attempt counts against the limit and no restart retries that send

### Requirement: Enrollment is a local decision for a specific destination

Only explicit review in a local terminal SHALL enable scheduled contact. Consent MUST name a paired sender, project, session, audience, purpose and cadence. The review MUST disclose the current and default limits and offline reply behavior. The application MUST reject a different binding or policy at confirmation. No activation may precede successful registration.

#### Scenario: A person confirms a first plan

- **WHEN** the person approves a plan in an eligible terminal
- **THEN** the selected profile retains its purpose and next due time after a successful registration, and only the personal cap control can raise the limit

#### Scenario: The person declines, the review changes or the user scheduler fails

- **WHEN** confirmation is absent, reviewed facts are stale or registration fails
- **THEN** the plan does not become active and the caller gets a reason without credentials or private prompt text in process arguments

### Requirement: An OS wake-up runs only selected due work

The scheduler SHALL invoke a bounded pass over due work in the selected local profile and exit. Neither an obsolete wake-up key nor an idle profile may launch a turn. A running receiver takes precedence. Otherwise the process SHALL use the same receiver lease, gateway identity, exact permission decisions and public outcome boundary as an open session.

#### Scenario: A wake-up runs twice

- **WHEN** two invocations overlap or a foreground receiver already holds the authority
- **THEN** only the receiver owner may proceed, no second platform connection or driver opens and each pending schedule advances at most once for its due window

#### Scenario: The platform has pending stop requests

- **WHEN** Telegram returns held replies while no gateway is active
- **THEN** the sender honors currently authorized stops without confirming those updates and blocks sending if it cannot inspect the whole backlog

#### Scenario: A user stops the last plan or replaces the installed executable

- **WHEN** the final withdrawal persists or the executable is updated
- **THEN** old jobs cannot restore withdrawn permission, and a valid registration continues to use its selected installation and private profile without storing messages or credentials in the OS task

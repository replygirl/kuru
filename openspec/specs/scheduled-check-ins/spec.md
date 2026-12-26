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

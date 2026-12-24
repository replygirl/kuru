# Spec Delta

## ADDED Requirements

### Requirement: Checked whole-dream decisions

Only a separate explicit action SHALL accept or reject a validated open dream. The runtime MUST reacquire serialized dream ownership, check the reviewed branch, base, head and record again and validate the entire staged change. It SHALL use the checked candidate publisher for acceptance and exact abandonment for rejection. A partial, ambiguous, changed, uncertain, resolved or missing selection MUST NOT mutate memory.

#### Scenario: A reviewed candidate publishes
- **WHEN** the exact open decision passes current validation and checked publication succeeds
- **THEN** all candidate stores including notes, summaries, membership and stage moves become live together, preserving unrelated live progress and issuing no new inference

#### Scenario: A completed dream is discarded
- **WHEN** rejection of the reviewed exact candidate is confirmed
- **THEN** its staged work including summaries is discarded and live history and unrelated candidates remain unchanged

#### Scenario: Eligibility fails
- **WHEN** an actor was interrupted before validation, the reviewed coordinates moved, a transition is unsettled or the report disagrees with the staged change
- **THEN** both decisions refuse with no promotion or abandonment and existing exact recovery remains available

#### Scenario: Live membership conflicts
- **WHEN** checked reconciliation cannot preserve both versions of membership
- **THEN** the runtime reports a conflict and keeps the whole candidate and independent live work intact

### Requirement: Reviewed compensating undo

Undo SHALL bind the reviewed dream's recorded identity to the latest live undoable change under dream ownership. It MUST restore the earlier membership and moved developmental stages in a single compensating revision. It SHALL preserve later conversations, current reports, dream summaries, episodes, digests and private records, including those of additions retained as archived peers.

#### Scenario: Later work remains intact
- **WHEN** a person undoes a changing dream after more conversation or a summaries-only dream
- **THEN** the changed membership and development revert with the later material and history intact

#### Scenario: A newer change supersedes the selection
- **WHEN** another changing dream replaced the undo record or the selected change was already undone
- **THEN** the action refuses without compensating a different revision

### Requirement: Proved review outcomes

The runtime SHALL separate confirmed acceptance, confirmed rejection and confirmed compensation from definite refusal and unresolved outcomes. An uncertain result MUST fence further mutations while retaining the original request for recovery. Recovery MUST NOT resend a transition or infer success from an absent branch or matching live values alone.

#### Scenario: An accepted request loses its reply
- **WHEN** a private transition is sent and the caller loses the reply
- **THEN** the runtime reports the decision as unresolved until existing typed recovery proves its actual outcome without replay

#### Scenario: A promoted revision was already live
- **WHEN** another session published a candidate before the reviewed action could dispatch
- **THEN** inspection may show that change but the stale action never receives credit for publication

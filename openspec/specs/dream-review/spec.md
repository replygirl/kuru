# dream-review Specification

## Purpose

People can inspect changes to the pool and developmental stages without seeing private deliberation. Each newly validated report carries the evidence needed to distinguish a completed dream from partial work, inherited history or an uncertain transition.

## Requirements

### Requirement: Validated dream reports retain completion evidence

After whole-dream validation the runtime SHALL append its existing report with the session, mode, original candidate creation identity, base, staged parent and actual developmental movement. Dreams MUST still attempt immediate checked publication. Earlier reports, partial work, uncertain transitions and evidence from a different branch, revision or mode MUST NOT qualify as proof of completion.

#### Scenario: A staged dream remains open
- **WHEN** the process stops after the final validated report is committed and before promotion
- **THEN** checked inspection can distinguish that exact completed work from a branch interrupted before the report

#### Scenario: An earlier report is inherited or a later write intervenes
- **WHEN** a new candidate includes an older live report or the reported candidate gains an unrelated private commit
- **THEN** the inherited or displaced report cannot authorize any decision

### Requirement: Bounded read-only dream projections

Runtime review SHALL provide revision-pinned pages of live dreams and typed details for the selected exact candidate. Each recorded detail SHALL expose additions, retirements, moved stages, sanitized refusal reasons and summary counts where available. Projections MUST omit instructions, private deliberation, summaries, raw provider errors and mutation capabilities.

#### Scenario: A human reviews the recorded decisions
- **WHEN** a dream changes the pool, advances a stage or refuses a proposal
- **THEN** the projection reflects the recorded outcomes and count without issuing provider requests or exposing private content

#### Scenario: A previous report lacks metadata
- **WHEN** a live page includes a report from before completion evidence was recorded
- **THEN** the runtime reports only known fields, with no invented session or developmental transitions

#### Scenario: A selected candidate has no inspectable report
- **WHEN** the checked state is uncertain, resolved or missing, or the selected record is malformed
- **THEN** inspection preserves that distinction without claiming promotion, abandonment or completion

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

### Requirement: Private terminal dream review

The terminal SHALL show checked live and staged dream reports in a draft-preserving overlay. It MUST show additions, retirements, moved stages, refusals with reasons and summary counts in readable form. It MUST identify open, conflicted, uncertain, resolved and missing selections and limit actions to the selected report's eligibility. Reading MUST NOT mutate memory, reveal private reasoning or require approval for automatic promotion.

#### Scenario: A staged record is missing evidence

- **WHEN** someone inspects an interrupted or uncertain candidate without a proved report
- **THEN** the terminal shows the recorded state, omits accept and reject and never infers publication from absence.

#### Scenario: Automatic publication

- **WHEN** a periodic, exit, headless or explicit dream goes live
- **THEN** the log shows its recorded decisions without any human approval step.

### Requirement: Explicit terminal decisions

The terminal SHALL accept on explicit request and ask once before rejecting a whole candidate including summaries or undoing the latest eligible membership or stage change while retaining summaries and later work. It MUST send the exact reviewed decision separately from inspection and display only confirmed outcomes. An unresolved action MUST offer a check of its original outcome and block further changes.

#### Scenario: The user declines

- **WHEN** a person cancels rejection or undo from confirmation
- **THEN** the inspected record stays visible and the candidate, live revision and membership stay unchanged.

#### Scenario: The decision changes memory

- **WHEN** the runtime confirms acceptance, rejection or compensation
- **THEN** the screen identifies the actual effect and the roster reflects any changed membership.

#### Scenario: The result cannot be confirmed

- **WHEN** a selection is stale or a reply goes missing
- **THEN** the screen reports refusal or uncertainty as appropriate and a later check never resends the action.

### Requirement: Companion candidate in whole-dream review

Review of a complete mixed dream SHALL bind both candidates. Accepting the staged dream MUST validate that binding and use the joint decision. Rejection or cancellation before a durable decision MUST leave both sets of changes out of live memory. A decision in progress SHALL retain its existing proof requirements across interruptions.

#### Scenario: A retained mixed proposal is accepted

- **WHEN** a reviewer reopens the staged project dream
- **THEN** acceptance cannot publish just the project changes or substitute another person's candidate.

#### Scenario: The proposal is refused

- **WHEN** the person rejects a mixed dream or cancels before the joint decision
- **THEN** neither main revision receives the rejected records, including on a later open.

### Requirement: Checked developmental history in the existing report

The dream record SHALL retain each actual stage, membership or parameter movement with its cause and previous value. Human review SHALL show that information for completed or staged work while omitting private messages, instructions and summaries. Before a reviewed decision the runtime MUST re-evaluate the exact staged effects, values and consumption against the earlier state.

#### Scenario: Inspect and compensate

- **WHEN** a person reviews a dream that changed roles and thresholds
- **THEN** the existing dream view shows the named causes and old and new values
- **AND** checked undo restores them together while preserving later conversation and retained identities.

#### Scenario: Evidence disagrees with the candidate

- **WHEN** the selected report omits or misstates any developmental change
- **THEN** the decision fails before publication or abandonment.

#### Scenario: Earlier reports

- **WHEN** a saved report predates the richer evidence
- **THEN** the view shows only recorded information without inventing a cause or parameter movement.

### Requirement: Review public evidence for new positions

A reported public formation SHALL distinguish its proposed label and runtime-derived public citations. Exact candidate review SHALL verify the same evidence and staged origin before acceptance. Undo SHALL archive the created identity with its own origin intact, subject to checks for later independent changes.

#### Scenario: Inspect and decide

- **WHEN** a user inspects a proposed or completed public formation
- **THEN** the report identifies the position and source references without exposing private histories, prompts or instructions
- **AND** missing or substituted support cannot authorize publication

#### Scenario: Preserve the position’s history

- **WHEN** the user undoes formation and later restores the same archived identity
- **THEN** the origin and position’s own history remain bound to it and the earlier speakers retain separate memories

#### Scenario: Reply ages out before a decision

- **WHEN** the staged proof is intact but later turns push an original reply out of the visible window
- **THEN** acceptance requests fresh examples and explicit rejection of the unchanged candidate remains possible
- **AND** a different newer quotation cannot take the place of the reviewed source

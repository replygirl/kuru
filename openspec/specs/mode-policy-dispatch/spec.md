# mode-policy-dispatch Specification

## Purpose
Make mode roles, peering, flow and facing govern actual runtime decisions while preserving the four built-in modes' behavior. Validate policy outputs before dispatch or publication, retain runtime authority over permissions and budgets, and publish each selected profile only with its durable configuration, topology and session.

## Requirements

### Requirement: Policy-owned runtime dispatch preserves built-in behavior

The runtime SHALL validate Roles, Peering, Flow and Facing decisions against the live topology, genuine pending input, nonself active edges, canonical relationships and eligible actors before any effect. A valid target is the sole initial recipient. Mode precedence governs later target and focus decisions. The runtime retains provider and tool execution, accounting, budgets, permission, cancellation, exact retry, persistence before publication and equal authority.

#### Scenario: Four built-in golden dispatches

- **WHEN** deterministic turns exercise target, focus, activation, continuity,
  cold ties, peer delivery, relationships, consultation and authorized peer work in each of
  the four built-in modes
- **THEN** normalized requests, recipients, contributions, speaker/reason,
  activation evidence, limits, event sequence and durable outcome match the
  reviewed current-turn baseline for that mode, with workspace tools available to each participant.

#### Scenario: Rejected peer policy edge

- **WHEN** a test-only Peering policy denies a formerly valid direct edge
- **THEN** the runtime produces the existing truthful refusal before mail,
  delivery event, recipient provider request, or tool side effect occurs.

#### Scenario: Flow suppresses consultation

- **WHEN** a test-only Flow policy returns no recipient for a speaking
  consultation
- **THEN** no consultation is enqueued or reported delivered, while the
  existing turn and tool budget behavior remains bounded.

#### Scenario: A policy redirects an explicit target

- **WHEN** a policy selects a different initial recipient for a valid
  explicit target or violates its own declared speaker precedence
- **THEN** the runtime refuses that selection before sending the targeted
  input to an unrelated actor.

#### Scenario: A mode favors activation over focus

- **WHEN** an automatic-first mode receives valid current evidence from a different eligible draft
- **THEN** the runtime admits its declared choice and still validates the live actor before dispatch.

### Requirement: Mode dispatch policy seams are effective and bounded

The runtime SHALL accept internal test profiles for existing modes without adding a shipping mode or policy executor. Roles govern seeds and coverage. Flow determines order, eligible participation, direct recipients and sharing. Facing selects an eligible speaking actor and reason. Later recipients MUST have pending work or a declared invitation through a newly active relationship. Validate edges and refuse invented identities, supervisor authority and permission or budget bypasses.

#### Scenario: Alternate facing selection

- **WHEN** a test-only Facing policy selects a different live eligible draft
- **THEN** that actor and reason appear in the provider request and typed event,
  with no change to tool permission or execution authority.

#### Scenario: Invalid policy output

- **WHEN** a policy returns an inactive recipient, a later recipient lacking
  both pending work and an authorized relationship invitation, an invalid contribution, or an ineligible speaker
- **THEN** the runtime rejects the result before external dispatch or public
  publication and preserves its prior durable topology.

### Requirement: Dream role validation remains runtime-owned

Dream topology validation and undo SHALL use the selected profile's Roles
seeds, required roles, and accepted roles while preserving candidate-only
dream writes, reconciliation, retirement coverage, and reversible undo. P8
SHALL NOT route dream consolidation, visibility, context, namespace, or memory
policy decisions; those remain P9 work.

#### Scenario: Required role retirement

- **WHEN** a dream proposal or undo would leave the selected profile without a
  required role
- **THEN** runtime validation rejects it with no candidate promotion or live
  topology publication.

### Requirement: Speaker lifecycle observation preserves mode authority

After the selected mode policy returns and the runtime validates an eligible speaker, Kuru MAY run the configured `speaker_selected` hook chain with a bounded projection of that selection. Hooks MAY observe or stop dispatch only. They MUST NOT replace the speaker, alter eligibility or reason, request another selection, mutate topology, or grant provider or tool authority. Hook output MUST be validated before any speaker event publication or provider request.

#### Scenario: Speaker dispatch is stopped

- **WHEN** a speaker hook validly stops an otherwise eligible selection
- **THEN** Kuru reports the stopped hook outcome and performs no provider request without selecting a substitute speaker

#### Scenario: Mode-invalid hook result

- **WHEN** a hook attempts to replace the selected speaker or reason
- **THEN** runtime validation rejects the result before speaker publication or dispatch and preserves the mode policy and topology

### Requirement: Added input at a scheduled request

The runtime SHALL offer waiting messages at an existing deliberation batch or speaking request, including the request following settled tools. The flow policy chooses among those recipients, subject to explicit input visibility. Apply pre-turn checks and rewrite provenance under the same operation. Preserve budgets, active requests and external effects. The turn MUST never pause to await user input.

#### Scenario: Mode-directed delivery
- **WHEN** two policies select different eligible recipients for the same correction
- **THEN** only each policy's chosen next requests receive the correction. Invalid recipients never receive it. No additional part, round, tool call or budget is granted.

#### Scenario: Tool in progress
- **WHEN** a message arrives while a tool is running
- **THEN** the tool settles once. The next eligible request includes the checked message alongside its ordinary results.

#### Scenario: Deny or rewrite
- **WHEN** the pre-turn hook denies or rewrites text
- **THEN** denial leaves the current turn running without that message. A rewrite sends only the replacement, including on later history reads. Original text remains the public user entry.

### Requirement: Equal workspace execution and bounded handoff

Every acting part SHALL use the same hook, instruction-review, permission, cancellation and settlement path. The runtime SHALL debit transfers and calls against one turn budget, release actor permits while awaiting peers, preserve deterministic mutation order and deliver results as declared. Only admitted contributions reach a speaker. The runtime records each true sender. Passing work or a speaking role MUST NOT expose another actor's private history or confer execution authority.

#### Scenario: A peer acts before selection
- **WHEN** a built-in part outside the eventual speaking role requests a permitted file change
- **THEN** the permission engine evaluates the request and the change, event and journal identify the acting part in each built-in mode.

#### Scenario: A different order
- **WHEN** a validated mode selects a speaker without first collecting drafts
- **THEN** it uses the eligible active recipients and real current evidence, makes no preliminary deliberation calls and invents no draft or report.

#### Scenario: Multiple hops at concurrency one
- **WHEN** a part passes work to another, which acts and passes work to a third
- **THEN** the turn completes without holding an actor permit across the wait, the configured destination receives the result and the budget includes both transfers and each action. Repeating the script reproduces order, senders, results and events.

#### Scenario: Shared budget and permissions
- **WHEN** any actor attempts a denied, approval-required or over-budget operation
- **THEN** denial wins for all actors, a headless approval request returns the structured permission-required result and exhausted tool capacity prevents further execution with a reported limit.

#### Scenario: A turn is cancelled
- **WHEN** cancellation reaches an actor awaiting work, a provider or a native tool
- **THEN** every outstanding wait settles, no further work dispatches and owned children are reaped. A progressing task has no independent wall-clock cutoff.

#### Scenario: A speaking request changes hands
- **WHEN** a mode changes the speaker or the inputs declared for that speaker
- **THEN** the runtime builds a fresh request with only the authorized contributions, current evidence and the actor's own private context. An item names its genuine sender only where attribution is authorized.

### Requirement: Deterministic and bounded participation

Before dispatch the runtime SHALL resolve the mode's shape and validate its initial recipients against live eligible actors. Deterministic inputs MAY include a target, focus, relationships, waiting mail, previous speaker, authored order, declared historical activation with its completed turn and missed turns. Skips MUST preserve identity, memory and accepted mail. A grant of a later place MUST respect the declared scope and turn budgets.

#### Scenario: The same pool uses all three shapes
- **WHEN** a mode requests all, a shortlist of one, a shortlist larger than the pool or facing-only
- **THEN** only the named recipients deliberate. Facing-only starts with an eligible speaking choice, without an invented draft or a prior signal counted as current.

#### Scenario: Reentry and direction
- **WHEN** a part misses turns under an addressed-only or missed-turn rule
- **THEN** it can be targeted immediately, returns through the declared rule and never receives an unrequested private draft or a failure for being skipped.

#### Scenario: A mode switches between facing-only and a shortlist
- **WHEN** a turn makes no shortlist decision and a later turn resumes one
- **THEN** only missed shortlist decisions count toward the declared return rule. A no-draft turn can neither put the entire pool on hold before the first shortlist nor release held actors.

#### Scenario: A person addresses one participant
- **WHEN** a turn is addressed directly to a part or relationship
- **THEN** no other part's count of missed decisions changes, and the addressed part's own count is cleared.

#### Scenario: An invited member has waiting mail
- **WHEN** a relationship formed during deliberation admits a member that was skipped and has unread mail
- **THEN** the member receives the person's request and then its mail, in one request.

#### Scenario: Late mail, relationships and explicit peer work
- **WHEN** another actor is addressed or its relationship becomes active during deliberation
- **THEN** only authorized invitations run. An initial bound can admit a late actor. A whole-turn bound includes every distinct deliberating actor, even on a peer task. Advisory consultation takes no place and consumes its normal budget.

#### Scenario: Repeated selection and shared limits
- **WHEN** a stored state and scripted completions are replayed with different completion timing
- **THEN** participant order, join causes, speaker and limit status agree. An exhausted budget records a limit without choosing a different shape.

### Requirement: Selected contribution delivery

The runtime SHALL validate the mode's contribution selection against genuine drafts, speaker inputs and applicable peering and visibility checks. Each admitted item and their combined delivery MUST be bounded. Delivery MUST retain true sender evidence while respecting attribution restrictions. No unselected draft or unrelated private history or note may join the speaking request.

#### Scenario: A restricted set of senders
- **WHEN** a declaration selects two contributors, one anonymous, while other actors supply drafts and private notes
- **THEN** the speaker sees only authorized items with permitted attribution, the runtime records both real senders and malformed selections are refused.

#### Scenario: A draft that does not fit
- **WHEN** the remaining space cannot hold a meaningful part of a selected draft
- **THEN** the draft is left out, and the turn record names its sender and recipient without its text.

### Requirement: Reproducible condition snapshots
The runtime SHALL apply one admitted state to participation, framing and tool availability for the turn. A state MAY reduce capabilities and workload. It SHALL NOT confer permissions, bypass limits or modify authored contributions. Recorded observations SHALL distinguish signal, estimate, confidence and effective rule. Pacing SHALL use recorded inputs, with the same outcome on replay.

#### Scenario: Lower capacity
- **WHEN** a declared signal enters a zone that reduces participation and disables an ability
- **THEN** the effective plan honors the limit, providers receive no offer for that ability and an invented call cannot exercise it.

#### Scenario: Unannounced framing
- **WHEN** a mode supplies an undisclosed framing cue
- **THEN** the person can inspect the frame, peer requests contain no frame identity or control metadata and the text of each contribution is preserved.

#### Scenario: A paced unit is held
- **WHEN** a unit reaches a declared hold and the session resumes
- **THEN** the level remains held until its declared release event and replay requires no new measurement or wait.

### Requirement: Recorded influences on the public voice
The runtime SHALL keep wordless contributions distinct from attributed text. Each configured public response SHALL retain the actual voice, effective drivers, declared way of speaking, applicable face and the separate expression and reported state when available. Neither reply inspection nor replay SHALL expose private drafts.

#### Scenario: Silent influence and a distinct public voice
- **WHEN** a wordless unit affects a speaker's activation
- **THEN** the event names the influence, kind and strength, without synthesizing a message in that unit's voice.

#### Scenario: Public exchange
- **WHEN** a checked pair speaks publicly
- **THEN** the listener sees separately attributed public responses and neither private draft is used as a public response.

#### Scenario: A second speaker who cannot answer
- **WHEN** the second speaker of an exchange has no place in the turn, or fails after the first has answered
- **THEN** a missing place stops the turn before either speaks, and a later failure keeps the first answer with a label that names who did not reply.

### Requirement: Isolated observation
The observer SHALL receive only the process or public content permitted by the declaration. An observation SHALL NOT route work, publish a message to an actor, influence selection or execute a tool.

#### Scenario: Process-only request
- **WHEN** observation of a settled turn is requested in a process-only mode
- **THEN** the observer sees only process facts, the request offers no tools and an invented tool call has no effect.

### Requirement: Bounded opportunity in ranked groups

An authored order SHALL narrow automatic participation to the first available tier, permit fallback after failure and re-admit peers according to the declared return. The runtime SHALL report the rule at each move. Explicit targets, active focus, eligibility, work limits and grant checks SHALL retain their force.

#### Scenario: A lower tier comes forward

- **WHEN** the first tier fails to draft and a budgeted second attempt is available
- **THEN** the second tier can speak, the third remains in reserve and the next eligible turn returns as declared.

### Requirement: Directed reach with recorded strength

A mode SHALL be able to constrain peer delivery between particular units or regions through directed distance and strength, in addition to existing access checks. A declared strength change from a completed turn SHALL be recorded with the session and applied once. No distance or strength SHALL widen a denied route.

#### Scenario: Differing pair strengths

- **WHEN** two runs differ only in strength across one directed boundary
- **THEN** the same attempted delivery can pass or be withheld, independent of the reverse direction.

#### Scenario: Resume after a change

- **WHEN** a recorded event changes strength and the session is reopened
- **THEN** the resulting link applies to later work and a retry of the recorded turn cannot change it twice.

### Requirement: Consent before acting on a peer

A mode SHALL be able to require the recipient's agreement for contact, work or membership. A request for agreement SHALL carry no proposed task or message. A declined, missing or withdrawn agreement MUST prevent the effect, report the declared consequence and leave the caller within its existing budget. Consent SHALL grant no otherwise withheld route, source or tool.

#### Scenario: A unit declines or withdraws

- **WHEN** the invited unit refuses or withdraws consent before an effect
- **THEN** the caller learns the result, the public record names the action and consequence, and the unit receives no withheld content or task.

#### Scenario: No response or blocked route

- **WHEN** the request cannot be answered or a mode withholds a required ability
- **THEN** the requested effect remains blocked without another implicit request.

### Requirement: Honest public provenance of a private impression

A declared mistaken attribution SHALL affect only the relevant actor's permitted view. The runtime MUST keep the true author and original text, label the impression and its real source for the person and leave the other party's memory untouched.

#### Scenario: A part mistakes its own contribution for a peer's

- **WHEN** a fixture applies the declared impression during a speaking request
- **THEN** the actor sees that impression, the event and completed record name the actual contributor, and the peer receives no extra work or history.

### Requirement: Priority inside the existing speaking decision

The runtime SHALL apply the current internal step, then ordinary matter order, among the admitted speaking candidates. The selected request SHALL name its matter. Human events SHALL retain the rule, prioritized matter and ordinary leading matter when named. Existing targeting, grants, activation, authority, budgets and ability limits SHALL still apply.

#### Scenario: Lower activation receives priority

- **WHEN** a fixed or need-based rule places a named matter ahead of the most active matter
- **THEN** the chosen peer handles its matter with one ordinary speaking opportunity and a recorded reason.

#### Scenario: Priority cannot obtain another opportunity

- **WHEN** a target, active focus or admission limit excludes the preferred peer
- **THEN** the runtime honors the existing restriction without another model request.

### Requirement: Shared progress on actual completion

A procedure SHALL advance only with the durable completion of work on its current step. It SHALL resume across sessions of the same mode and project, honoring the checked condition and return rules. Exact retries, concurrent completions of one step and refused checkpoints SHALL NOT cause an extra advance. Stop SHALL prevent later use of a stale cursor.

#### Scenario: Continue and return

- **WHEN** a second session completes a step whose successor requires additional work
- **THEN** it observes the earlier session's progress and returns to the declared earlier step.

#### Scenario: Concurrent completion and stop

- **WHEN** sessions complete the same step or a stop races with completion
- **THEN** the shared state advances at most once and a recorded stop prevails on later admission.

### Requirement: Authorized A2A exchange by each acting part

The runtime SHALL offer configured A2A aliases to every admitted part with workspace tool access during deliberation, work for peers and speaking. Each explicit send MUST use the acting part's opaque context, alias permission and shared allowance. Its receipt MUST remain private to that actor. Only contributions and messages permitted by the mode may carry information onward.

#### Scenario: Work before speaking

- **WHEN** two acting parts address the same alias in a turn
- **THEN** only their explicit messages reach the agent, with separate opaque contexts, individually attributed private records and debits against the same allowance.

#### Scenario: Restricted execution

- **WHEN** the mode withholds workspace tools, the alias is denied or the allowance is spent
- **THEN** a proposed send cannot fetch a card or transmit a message.

#### Scenario: A peer contributes an answer

- **WHEN** an acting part receives a private agent result and submits an explicit contribution to a speaker
- **THEN** visibility and contribution rules govern the contribution and no other part receives the original receipt or unrelated private history.

### Requirement: A current and bounded invitation

An opening preference SHALL only narrow a verified set of eligible peers. The runtime MUST preserve target, tier, consent, permission, budget and source checks. Current ties MAY use live focus, and the selected profile MAY disallow a speaker change after any reply text. Register wording SHALL stay local to the intended participant.

#### Scenario: First opportunity and waiting mail

- **WHEN** a selected profile prefers a named opening and a later turn has waiting messages
- **THEN** current direction and eligible ties can take precedence and a waiting participant is considered before an ordinary absence
- **AND** the session preference contains only identities, is harmless when absent on older sessions and cannot deliver or expose content

#### Scenario: A fresh bid

- **WHEN** a profile requires a current bid reason and gives focus a vote on tied scores
- **THEN** a blank reason is refused, a stronger fresh bid wins, a live focus can settle a fresh tie and no earlier score or speaker can supply a missing bid
- **AND** direct address wins for a live eligible target

#### Scenario: No extra work on a direct turn

- **WHEN** a direct route applies to the authorized request
- **THEN** the selected peer receives its own ordinary instructions and exactly the allowed work without preliminary deliberation
- **AND** a partial answer cannot change voice under a before-text policy

### Requirement: Admission of a joint proposal

A joint bid SHALL cost an admitted actor action and require an active member, current participation and authorized attributed delivery. The runtime MUST recheck the whole group before selecting it and protect the member drafts. A restricted relationship MUST NOT gain an independent public answer through an old focus, a direct target, incomplete evidence or an action after selection.

#### Scenario: Matching authorized proposals

- **WHEN** the relationship wins a live contest with all bids present
- **THEN** its current contributions carry the agreed words and attribution without disclosing member drafts or tools
- **AND** private action receipts, logs and traces make no additional proposal content public

#### Scenario: Missing current authority

- **WHEN** a bid is absent, contact is revoked, delivery is withheld or a member cannot complete a contribution
- **THEN** that joint answer is unavailable even if the relationship answered earlier
- **AND** a direct request to an unavailable relationship fails without a substitute provider request

### Requirement: Evidence before settling a matter

A typed agreement SHALL use the ordinary conflict publication boundary and authorized membership. A tested alternative MUST require the closing member to acknowledge a successful practical check it performed after offering that alternative in this turn. An observation from the same invocation as the acknowledgment, another actor, another offer or a prior turn SHALL NOT suffice.

#### Scenario: A claim meets a failed check

- **WHEN** an actor relies on a story, rejected operation, unsuccessful result or a proposed check it has yet to observe
- **THEN** its agreement cannot settle a tested alternative
- **AND** no new provider request, permission, or tool budget is granted to obtain a result

#### Scenario: Deliberate agreement

- **WHEN** authorized offers match under the active declaration and the last member provides any required evidence
- **THEN** one checked publication records the terms in that relationship's scope
- **AND** broadcasts, other peers and public receipts do not disclose private wording or result contents

### Requirement: Actual checks affect only current work

A cue from a file read or shell command SHALL require an admitted host result. The cue SHALL influence selection only for this turn. It MUST NOT raise an authority or participation limit, override a target, route private inputs, manufacture a report or replace an answer after public text has begun.

#### Scenario: A blocked attempt and recovery

- **WHEN** a batch includes a failed check and a successful one
- **THEN** the failed check has priority regardless of return order
- **AND** a later successful check can restore a different choice before speech within the declared passing rule
- **AND** no transient weight alters the saved activation value

#### Scenario: A later opening

- **WHEN** a result invites another part before the last permitted deliberation wave
- **THEN** the part can enter only through the explicit joining policy with current availability, opportunity, route, contact and ordinary capacity
- **AND** the invitation conveys no result, tool argument or additional authority

### Requirement: IFS earns a voice on each request

The IFS profile SHALL admit an addressed individual directly or rank relevant peers under the common gates and budget. Current support chooses a speaker, with active focus breaking a tie and authored order available for silence. The runtime SHALL admit a joint reply only on all members' current contributions, preserve earlier sessions and retain completed receipts across a change of policy.

#### Scenario: A recovery request changes

- **WHEN** a failed migration presents a choice between quick repair and protecting evidence, and later observations change the risk
- **THEN** the first request invites both strategies and the affected concern. Only current bids count on the next request. No participant has to reveal private material to be heard.

#### Scenario: Use stored membership safely

- **WHEN** a person opens an earlier project, repeats an exact request and then asks for new work
- **THEN** the earlier answer returns without provider work. The current policy governs the new request. Identity records and private ownership survive switching out of and back into the mode.

#### Scenario: A group cannot be made to agree

- **WHEN** one member withholds support or the person directly targets a group
- **THEN** no joint speaker is manufactured. The person can address an individual or focus the relationship for discussion.

### Requirement: Reviewed authored mode activation
Kuru SHALL capture user and reviewed project definitions once per invocation. A project definition MUST be covered by workspace trust. Selection, resume, switching, dreaming, recovery and inspection MUST use the requested identity. If its file is absent or unusable, public history MUST remain accessible and a turn MUST be refused without substituting another mode.

#### Scenario: Change or remove the selected mode
- **WHEN** a reviewed project file changes or a saved mode is unavailable
- **THEN** fresh review precedes new project authority, the terminal offers repair or another choice, and the CLI can still list and export the saved conversation.

#### Scenario: Inspect a profile
- **WHEN** a person inspects the available modes or the current mode
- **THEN** Kuru reports source, availability, defaults, contested claims and departures, and labels an authored profile with its own title.

### Requirement: Reconcile edited authored parts
The memory owner MUST reconcile file membership by stable identity, preserve retirement and dream additions, archive missing parts reversibly and keep earlier memories and renamed modes separate. An active session MUST NOT consume an instruction it did not review. An incompatible stored definition MUST stop the next turn before inference. A launch MUST NOT replace a definition that another launch adopted after it started or last opened that mode.

#### Scenario: Revision and dream undo
- **WHEN** a file edits wording, adds or restores an identity or removes one after a dream
- **THEN** current file text follows that identity, archived histories survive, dream changes remain unless undone and undo never restores older file wording.

#### Scenario: Undo between file edits
- **WHEN** a dream is undone after later launches have added and withdrawn an identity
- **THEN** the pool keeps what each launch supplied and paused, and a later file that restores the identity makes it active again.

#### Scenario: A withdrawn relationship kind
- **WHEN** a file no longer admits the kind or members of a stored relationship
- **THEN** the mode stays usable, the relationship leaves routing and focus with its sides and history kept, and it returns once a later definition admits it.

#### Scenario: Concurrent sessions
- **WHEN** another launch reconciles different instructions for the same identity
- **THEN** the earlier session detects the mismatch before running with any replacement instruction.

#### Scenario: Returning to an edited mode
- **WHEN** a launch switches or resumes into an authored mode whose stored definition another launch has changed
- **THEN** it keeps its current session, adopts nothing and asks the person to reopen
- **AND** a launch that finds the stored definition as it was at the start adopts its own reviewed edit.

### Requirement: Polyvagal responds to the current task

The Polyvagal mode SHALL start an ordinary discussion with up to two eligible peers. An explicit task cue or a current check can adjust the influence of current bids. The runtime MUST preserve original evidence, keep the same authority and checks, admit any later peer within the existing budget and drop the temporary weighting at turn end.

#### Scenario: A blocked repair gets a successful check

- **WHEN** a current authorized check fails before the answer and a later check succeeds
- **THEN** Conservation can join on the failure and Connection can enter on recovery under the ordinary admission rules
- **AND** the public voice can change before answering without copying a private result to peers

#### Scenario: A person gives a short instruction

- **WHEN** the request is an exact supported single action
- **THEN** one voice can act without asking the others for preliminary drafts
- **AND** a mention inside a longer request confers no such shortcut

#### Scenario: No new evidence

- **WHEN** a part reports a claimed success or a new request follows a previous task cue
- **THEN** the claim or prior cue alone cannot stand in for a fresh observed check
- **AND** a request to reduce work does not lower authorization or verification requirements

### Requirement: Admit an evidence request only once

For a conflict with a single exchange, the runtime SHALL admit at most one peer-work request or speaking consultation between its members during a turn while the matter is open. The first admission counts for the whole relationship in either direction. It MUST NOT carry into another turn.

#### Scenario: Further requests after the first admission

- **WHEN** either member tries again during a handoff, a continuation, a change of speaker or the revision of an open proposal
- **THEN** the attempt is refused before another job, recipient request or delivery notice
- **AND** no private request body or hidden relationship detail appears in the refusal

#### Scenario: A request cannot be admitted

- **WHEN** a route, permission, input, capacity check or other open matter prevents admission
- **THEN** none of the affected allowances is consumed
- **AND** neither a held message nor an ordinary one-way contribution requests a consultation

#### Scenario: An unrelated contribution

- **WHEN** a member checks the workspace, asks an unrelated peer, votes or acts on a later turn
- **THEN** the spent allowance does not interfere
- **AND** all ordinary authority, participation and budget checks continue to apply

### Requirement: An explicit Freudian compromise

The Freudian built-in SHALL ask the eligible roster on an ordinary decision. A current bid can carry any individual voice. The members of a polarization MUST have only one evidence request between them per turn while the conflict remains open. Only agreement on a preserved aim, a respected limit and what remains unresolved can close it.

#### Scenario: Pressure to finish

- **WHEN** a promised release and an uncertain rollback pull in opposite directions
- **THEN** the peers can test a constraint under ordinary authority
- **AND** a different offer or no remaining time leaves the matter open and unaccepted terms private

#### Scenario: Fresh evidence changes the decision

- **WHEN** every participating member accepts the same compromise
- **THEN** the relationship records the terms in this session
- **AND** the terms do not select a speaker, grant a veto or expose the private sources

#### Scenario: One individual is addressed

- **WHEN** the person asks a live part directly
- **THEN** it can check evidence in its own draft before speaking
- **AND** the request does not automatically ask every other part to draft

#### Scenario: An earlier directed answer

- **WHEN** an existing project reopens and replays an earlier group-directed answer
- **THEN** its session, identities, speaker and private notes survive
- **AND** a new unsupported group address is refused before any provider call

### Requirement: Jungian alternatives need a received observation

The runtime SHALL apply the Jungian declaration's two-part opening, permitted later invitations and current bids. A session polarization MUST stay open until matching offers and a confirming member's successful check support the same alternative.

#### Scenario: An analogy suggests a third option

- **WHEN** Continuity and Shadow take opposite positions and a peer offers an alternative or an incident with a source
- **THEN** a failed or absent check leaves the matter open even when the alternative appeals to both peers
- **AND** the presentation of the result gives no listener a right to see private notes or peer work

#### Scenario: Evidence changes

- **WHEN** the same proposed test succeeds, reaches a member and leads to its renewed endorsement of matching terms
- **THEN** the relationship can retain the agreement and its confirming observation
- **AND** the strongest eligible current bidder can speak without a previous winner's priority

#### Scenario: Original identities

- **WHEN** a project from the preceding declaration reopens, replays a completed answer and switches away and back
- **THEN** the original speaker and owner-scoped note survive and the current declaration applies to fresh requests

### Requirement: Bounded answers between named peers

A declared exchange SHALL allow at most one question in an ordinary turn. Only its designated live recipient with the current receipt can answer. A reply to another destination or with another kind SHALL leave the question open. Only a requested and authorized first repair may repeat it. All actions SHALL respect existing budgets, authority, privacy and delivery rules.

#### Scenario: Complementary answer

- **WHEN** a peer sends a question to the named role and receives the requested kind back from that recipient on the issued receipt
- **THEN** both participants see the directed outcome and the turn admits no further question or reply

#### Scenario: A different kind or destination

- **WHEN** an answer changes kind or destination
- **THEN** the original stays open, an authorized clarification repeats the exact question at most once and a later mismatch cannot renew the allowance
- **AND** a third recipient gets only the answer deliberately directed there with its attribution

#### Scenario: Absent or changed authority

- **WHEN** the offer, participant, role, visibility, contact, mail authority or exact receipt is absent or superseded
- **THEN** no unauthorized delivery or repair occurs and the action confers no new authority

#### Scenario: Ordinary limits and private history

- **WHEN** the turn runs out of rounds or is replayed
- **THEN** no new request is scheduled for the exchange, private evidence stays with its admitted participants and a missing answer remains unresolved

### Requirement: Select a reviewed composition

The captured mode catalog SHALL resolve a flat composition only after checking all member definitions and declared precedence. A partial member MUST be inspectable and unavailable as a standalone mode. Selection and resume MUST validate the saved combination before work. A mode change SHALL take effect between turns. The terminal and CLI MUST make the members, decisions and unavailable definitions discoverable.

#### Scenario: Saved precedence changed
- **WHEN** a member file is missing or the captured policies differ from the selected combination
- **THEN** Kuru refuses the affected launch before writing membership or dispatching a provider and keeps the conversation available for inspection.

#### Scenario: Select between turns
- **WHEN** a person chooses a composition and later leaves it
- **THEN** each turn uses one reviewed profile and the public transcript remains continuous.

### Requirement: Independent access to an acting part's background work

The runtime SHALL bind each job to its initiating part, session and mode. Every operation MUST enforce current eligibility. Access to output by another active part and taking over control SHALL independently require the mode's corresponding grant. A current shell denial MUST prevent all further part reads of the job.

#### Scenario: Handoff by an eligible peer

- **WHEN** a peer receives a valid handle and the mode grants background results and takeover
- **THEN** that peer can read new output and stop the command within its own permissions and turn budget, without receiving the initiator's private history

#### Scenario: Peer without both grants

- **WHEN** the mode withholds results, takeover or both
- **THEN** the peer cannot exercise a withheld action, including reading output through a stop reply

#### Scenario: Shell denied during execution

- **WHEN** shell authority is denied after a start
- **THEN** no part, including the initiator, can retrieve further output, and the person and runtime remain able to stop the job

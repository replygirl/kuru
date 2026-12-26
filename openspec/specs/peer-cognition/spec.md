# peer-cognition Specification

## Purpose
Define equal persistent framework actors, bounded direct peer communication,
isolated memories and temporary speaking relationships. Preserve role coverage,
memory ownership and reversibility as dreaming changes the pool's membership.

## Requirements

### Requirement: Equal persistent framework actors

The runtime SHALL provide IFS, polyvagal, Freudian and Jungian modes as pools of peers with stable identities and isolated durable histories, without a supervisory LLM owning the pool.

#### Scenario: Peer continuation
- **WHEN** one actor addresses a different active actor
- **THEN** the runtime delivers the message directly within the configured execution budget and records its source and destination.

#### Scenario: Private history
- **WHEN** an actor is invoked after another actor stored private content
- **THEN** the unrelated actor's private content is absent from the invocation context.

### Requirement: Persistent temporary relationships

The runtime SHALL validate relationships among distinct active peers using the mode's admitted kinds, sizes and direction. The reference kinds protection, polarization and alliance retain their two-to-four member bounds and canonical IDs. A relationship SHALL be able to speak as one identity with durable history isolated from nonmembers. A named combination SHALL report each participating unit's degree.

#### Scenario: Relationship reactivation

- **WHEN** the same members reactivate the same relationship kind after another identity spoke
- **THEN** its canonical identity and previous relationship memory are retained.

#### Scenario: Several degrees behind one voice

- **WHEN** a fixture activates a named group
- **THEN** the request and events identify the declared kind, member sides and direction, and the person sees the degrees behind one outward voice.

### Requirement: Bounded reversible dreaming

The runtime SHALL offer explicit, periodic and session-end dreaming that can
propose new peers and retire existing peers while preserving role coverage,
configured size limits and recoverable prior topology.

#### Scenario: Evaluate a dream candidate
- **WHEN** the harness runs or reverses a dream operation
- **THEN** A newly accepted peer
  addition SHALL persist a canonical equal-peer instruction consisting exactly of
  `PEER_INSTRUCTION + "\n\nYour tendency: "` and the proposal's nonblank authored
  tendency. The core instruction constructor SHALL check the incoming
  instruction's existing 8,192-byte limit before canonicalization.
- **AND** Canonicalization
  SHALL remove only repeated exact copies of that complete leading canonical
  prefix and SHALL preserve the remaining tendency bytes; blank or prefix-only
  remainders SHALL be rejected. The bounded rule applies again to every new
  proposal, so an already-wrapped persisted instruction larger than 8,192 bytes
  is not thereby valid as new input.
- **AND** Builtin peer identities and instructions,
  existing persisted peers, reload, and historical branches SHALL not be
  rewritten by this construction.
- **AND** The complete dream SHALL use an isolated candidate memory view and promote only
  from its recorded live base. Cancellation and storage failure MUST NOT expose
  partial active memories. Individual model/proposal errors SHALL remain report
  rejections. Undo SHALL add a compensating revision, retaining conversations and
  preferences written afterward.

#### Scenario: Canonical accepted addition
- **WHEN** a valid dream `Add` proposal supplies an unwrapped nonblank tendency
- **THEN** its promoted new peer has exactly one canonical equal-peer prefix followed by that unchanged tendency.

#### Scenario: Repeated leading canonical prefix
- **WHEN** a valid dream `Add` proposal begins with one or more exact complete canonical prefixes followed by a nonblank tendency
- **THEN** the promoted new peer has one canonical prefix and the same remaining tendency bytes, without altering similar text elsewhere in that tendency.

#### Scenario: Bound before normalization
- **WHEN** an incoming dream `Add` instruction exceeds 8,192 bytes, including an otherwise canonical wrapped result
- **THEN** the proposal is rejected before normalization and other independently valid proposals retain their accepted result.

#### Scenario: Prefix-only addition
- **WHEN** a dream `Add` instruction is blank or contains only repeated complete canonical prefixes and whitespace
- **THEN** the proposal is rejected and no new active peer is persisted.

#### Scenario: Restore prior topology
- **WHEN** the user reverses an applied dreaming change
- **THEN** the previous active membership is restored.

#### Scenario: Invalid retirement
- **WHEN** dreaming proposes retiring the last active actor for a framework role
- **THEN** the proposal is rejected without deleting that actor's history.

#### Scenario: Interrupted dream
- **WHEN** a dream is cancelled after a peer stores candidate notes and before promotion is accepted
- **THEN** those notes and candidate topology remain absent from live memory.

#### Scenario: Interrupted promotion reply
- **WHEN** cancellation interrupts the reply to an accepted promotion
- **THEN** the complete candidate may become active atomically and its durable outcome is reconciled before further runtime work.

#### Scenario: Later conversation survives undo
- **WHEN** the user chats and changes preferences after a dream, then undoes it
- **THEN** previous active membership returns while later messages and preferences remain durable after reopening.

### Requirement: Resource budgets

The runtime MUST bound parallel model calls, peer rounds and tool calls, and
permit cancellation. `TurnOutput` MUST name tool-call and peer-round exhaustion
separately, while an empty final model response MUST be a separate response
outcome rather than a third budget. The existing `limited` field SHALL remain
for compatibility. A v0.3.2 output carrying only `limited: true` MUST remain
readable with an explicitly unspecified legacy limit reason rather than a
guessed attribution.

#### Scenario: Cyclic peers
- **WHEN** peers repeatedly request each other
- **THEN** processing ends at the configured peer-round budget with that reason observable.

#### Scenario: Tool exhaustion
- **WHEN** a turn attempts more tool calls than configured
- **THEN** processing remains bounded and the output identifies the tool-call limit.

#### Scenario: Empty response
- **WHEN** the speaking loop produces no final text
- **THEN** the output identifies an empty-response outcome separately from both budgets.

#### Scenario: Legacy limited output
- **WHEN** a stored v0.3.2 output has `limited: true` without a typed reason
- **THEN** replay reports a legacy unspecified limit and does not invent a budget.

### Requirement: Stable speaker selection

The runtime SHALL apply the mode's declared precedence for a caller target,
a live focus and automatic selection. The four reference profiles SHALL prefer
the caller target, then the live focus. In automatic selection they SHALL
consider only successful deliberators. Current activation outranks an absent
report even at zero. Tied maxima SHALL favor the previous completed speaker.
With no current activation the built-ins SHALL use authored order.

#### Scenario: Resolve a tie without a previous speaker
- **WHEN** a cold tie needs a deterministic choice
- **THEN** When a cold
  tie remains, it SHALL choose the first eligible identity in the built-in mode's
  authored part order: Self first for IFS, Connection for polyvagal, Desire for
  Freudian and Continuity for Jungian, then each mode's next authored identity.
  Only when no authored identity is an eligible tied candidate SHALL stable
  ascending ID order decide. Turn count MUST NOT change these tie-breaks.

#### Scenario: Resume a session and explain the selection
- **WHEN** a completed speaker may inform another choice
- **THEN** The last
  completed speaker SHALL persist with session state and old sessions without that
  value SHALL remain readable. Selection reasons SHALL identify the actual rule in
  the event trace without changing existing speaker-event meaning or peer
  authority.

#### Scenario: Equal activations across turns and resume
- **WHEN** a reference profile's same eligible peers share the highest activation across completed turns or after resuming the session
- **THEN** the previous completed speaker remains selected independently of turn count.

#### Scenario: Fresh bids outrank focus where declared
- **WHEN** a profile such as the shipped IFS declares target, then bids, and no caller target is set
- **THEN** the highest fresh bid speaks, a live focus only settles a tie it is part of, and any other tie follows authored order with no preference for the previous completed speaker.

#### Scenario: A different peer has greater activation
- **WHEN** an eligible peer has strictly greater activation than the previous speaker
- **THEN** the higher-activation peer is selected and the reason identifies activation as decisive.

#### Scenario: Cold authored facing
- **WHEN** a fresh session has multiple eligible maximum-activation peers and no previous completed speaker
- **THEN** the first eligible identity in that mode's authored order speaks and the reason is `mode-authored-order`.

#### Scenario: Missing or ineligible prior speaker
- **WHEN** there is no previous completed speaker or that identity is not among the eligible maximum-activation peers
- **THEN** authored mode order selects an eligible maximum before stable ID order is considered.

#### Scenario: No eligible authored identity
- **WHEN** a cold maximum-activation tie contains no eligible built-in authored identity
- **THEN** stable ascending ID order selects one tied identity and the reason is `stable-id-order`.

#### Scenario: Turn fails before completion publication
- **WHEN** speaking fails or is cancelled before publishing completed session state
- **THEN** it does not replace the session's last completed speaker.

#### Scenario: Existing target and focus behavior
- **WHEN** a caller target, or a valid active focus in a reference profile, selects the identity
- **THEN** that precedence remains effective and its reason is observable without requiring a new command or setting.

### Requirement: Projected semantic turn events

Every semantic turn event MUST cross the shared bounded recognizable-secret
projection before broadcast, returned `TurnOutput`, journal persistence or
journal replay.

#### Scenario: Render a semantic event
- **WHEN** a turn emits information for a public consumer
- **THEN** Structured state, peer and relationship detail SHALL be
  projected as JSON before serialization into the existing event detail string so
  useful nonsecret fields remain. Text detail SHALL use the shared text projection. The response event MUST contain only a completion marker; `TurnOutput.text`
  remains the authoritative answer.
- **AND** Projection or structured parsing failure MUST
  produce a fixed withheld marker and MUST NOT fall back to raw data. This
  semantic event contract is separate from the operational JSONL trace.

#### Scenario: Structured secret-bearing event
- **WHEN** state, peer or relationship detail contains recognizable credentials in keys or values
- **THEN** broadcast, JSON output, journal state and retry replay preserve safe structure and contain no raw credential.

#### Scenario: Completed response event
- **WHEN** a turn completes with answer text
- **THEN** that text appears in `TurnOutput.text` and the transcript, while its response event contains only a completion marker.

#### Scenario: Legacy journal replay
- **WHEN** an old journal contains raw structured or textual event detail
- **THEN** replay applies the current projection before any event leaves the runtime without rewriting historical revisions.

### Requirement: Bounded actor recovery

The runtime SHALL detect an ended or stalled active part or relationship worker, release its permit and restore the same identity, namespace, provider and session permits before later work. It MUST allow at most three replacements per continuously registered identity in one harness and zero automatic redispatches. On exhaustion the identity SHALL remain active and report why it is unavailable.

#### Scenario: Lost response
- **WHEN** an actor ends during a provider request
- **THEN** the invocation remains unreplayed, its durable history and usage evidence survive, the next request can reach the same identity and unrelated peers receive none of its private history.

#### Scenario: Progress and silence
- **WHEN** a provider stops making progress during streaming or a sizing probe, or an actor reports a typed memory operation deadline
- **THEN** the lost operation releases capacity and triggers recovery while ongoing progress, a wait for a parallel permit, a permission prompt, cancellation and ordinary provider errors consume no replacement count.

#### Scenario: Delayed accounting
- **WHEN** the provider has delivered an event and its observer is recording usage
- **THEN** provider silence starts again when the observer returns, and an accounting failure keeps its own typed cause.

#### Scenario: Repeated loss
- **WHEN** the third replacement of the same worker is lost
- **THEN** further requests report its unavailability and reason, other identities can still answer and membership and role coverage remain intact.

#### Scenario: Recovery barriers
- **WHEN** an actor has ended before or during an aborted turn drain, owner loss cleanup or shutdown
- **THEN** observed task termination satisfies its barrier and cleanup still awaits the remaining workers and checks memory outcomes.

### Requirement: Sustained per-session parallelism

Each session SHALL retain its own configured `max_parallel` bound on actor provider calls across turns and consultations. Interruptions and failures MUST release permits before later work can consume them.

#### Scenario: Concurrent sessions under load
- **WHEN** sessions on one project repeatedly mix successful turns, failures, cancellation and consultation with enough runnable peers
- **THEN** each independently reaches its configured bound, never exceeds it and can saturate again after interruptions.

### Requirement: Screen final dream additions

After any hook rewrite and before candidate promotion, the planner SHALL deterministically check each proposed peer name and tendency. It MUST reject reserved person and application voices, impersonation of a peer or relationship, concealed text, borrowed runtime framing, and documented claims of control over peers, tools, budgets, instructions, people or another peer's private memory.

#### Scenario: Rejection isolates the refused proposal

- **WHEN** a peer addition fails screening
- **THEN** the report SHALL identify the failed rule without echoing the refused content.
- **AND** the rejection MUST affect only that proposal. Checks SHALL leave stored peers, summaries and accepted tendency bytes unchanged.

#### Scenario: Mixed proposals
- **WHEN** a dream proposes a disguised person label, a tool grant and an ordinary tendency describing a manager, judge or protector
- **THEN** the first two fail with named rules and the ordinary tendency can still be promoted with the canonical prefix.

#### Scenario: Final proposal matters
- **WHEN** a hook rewrites a proposal to imitate a phase header or claim authority
- **THEN** planning rejects the rewritten proposal before any topology change and neither promotion nor recovery installs it.

#### Scenario: All additions rejected
- **WHEN** all proposed additions fail screening
- **THEN** topology remains unchanged, other dream work may complete and later peer requests exclude those additions.

### Requirement: Turn-local activation governs each speaking decision

The profile SHALL declare how a participant establishes activation, whether
and how an earlier value fades, a fallback when no value is established,
and whether the speaker may pass. Earlier activation SHALL influence a choice
only alongside current evidence for that identity from the same mode and
session. Only a completed turn MAY publish evidence for later turns. A prior
or missing report MUST NOT independently count as a current value.

#### Scenario: Observe each choice before dispatch
- **WHEN** a participant is chosen to speak
- **THEN** Every dispatched choice SHALL have one speaker selection event with its
  reason and applicable numeric evidence. The speaker-selected hook MAY stop
  each choice before publication and dispatch. It MUST NOT substitute a speaker.

#### Scenario: Stale and absent reports

- **WHEN** a participant reports zero during deliberation while another has only an earlier high report
- **THEN** the automatic maximum among reports belongs to the current reporter, including after resume.

#### Scenario: No evidence

- **WHEN** no participating identity supplies evidence this turn and no direction applies
- **THEN** the mode's fallback applies and the event distinguishes missing activation from zero.

#### Scenario: Fading after completed turns

- **WHEN** two profiles apply different fading rules to the same prior and current evidence
- **THEN** their effective rankings can differ reproducibly without waiting for time to pass.

#### Scenario: A speaker passes

- **WHEN** a valid report by the speaker changes the leading identity and the profile allows passing
- **THEN** the runtime checks the next identity and hook, records that choice, uses the new actor's own context and shares the existing budgets. The final speaker appears in the settled session, transcript and output.

#### Scenario: A speaker holds

- **WHEN** the same change occurs under a fixed-speaker profile
- **THEN** the initial speaker continues with no additional selection event.

### Requirement: Active relationships constrain addressed work

An active relationship SHALL apply its declared side, direction and addressing restrictions to member and outside traffic in addition to live identity, visibility, delivery and tool checks. The sender MUST learn of refusal. A change of side MUST preserve the canonical ID, namespace and existing relationship history. The declared lifetime, accepted cues and current reports SHALL feed activation and the normal facing order without introducing another selection or a privileged actor.

#### Scenario: Reverse and release a directed edge

- **WHEN** an active directed pair exchanges messages in both directions and subsequently changes sides
- **THEN** the disallowed sender learns of the refusal, reversing the sides reverses the allowed direction without changing identity, and release removes the temporary restriction.

#### Scenario: A relationship yields

- **WHEN** a current cue or state report satisfies a declared lifecycle condition
- **THEN** the corresponding activation, yield or end takes effect under the mode's stated precedence and completed-session rules.

### Requirement: Record relationship formation and engagement

The runtime SHALL retain a record of every new relationship formation and explicit or mode-driven engagement under its canonical identity. Each record MUST carry the selected session, any admitted turn and a typed proposer. The record SHALL commit with its corresponding operation. A missing older formation MUST remain unknown.

#### Scenario: A peer forms a relationship and someone selects it later

- **WHEN** a participating peer proposes a relationship during a turn and the user activates it in another session
- **THEN** inspection after reopen identifies the peer and its turn separately from the later user action and its session.

#### Scenario: A mode engages an existing relationship

- **WHEN** a mode selects the relationship at turn completion
- **THEN** the final engagement is recorded with that turn even if the focus immediately expires, without storing private triggering text.

#### Scenario: An older relationship or a failed change

- **WHEN** a preexisting relationship has no formation record or a requested activation did not commit
- **THEN** inspection preserves the gap without inventing past activity.

### Requirement: Human inspection of the peer pool

The runtime SHALL project current membership, role, availability, focus and each last modeled report without instructions or inferred state history. Human inspection SHALL page every retained relationship history and notes row newest first under the selected identity, including inactive relationships. Only authorized note text and text proved public for this relationship and session MAY appear. Omitted private content MUST remain identifiable as such.

#### Scenario: Page a relationship across a later write

- **WHEN** a reader continues a history or notes page after another append
- **THEN** older rows retain their original IDs and session attribution at the first revision, and an unrelated stream or owner cannot reuse the cursor.

#### Scenario: Private work mixed with a public answer

- **WHEN** one relationship retains private inputs, drafts, reasoning, tool records, a public answer and a note
- **THEN** the answer and note are readable without disclosing private bodies, member notes or instructions, generating another prompt or writing memory.

### Requirement: Only declared voices participate as actors

The runtime SHALL include a silent unit in the roster and report its degree and declared influence while omitting it from provider actors, private memory, speaker candidates, worker and dream dispatch. A directed request for it MUST identify the silent unit in the refusal. Direct access to inner members SHALL respect the declared boundary in addition to ordinary delivery and visibility checks.

#### Scenario: Silent drive

- **WHEN** a drive has a degree and no peer voice
- **THEN** the degree is visible in turn evidence and influences the normal choice without an invocation or a private history for the drive.

#### Scenario: Inner reach

- **WHEN** an outside peer addresses a protected inner member
- **THEN** the sender receives the ordinary refusal unless the enclosing rule admits that contact and all other checks agree.

### Requirement: Reversible live changes keep identities and private histories separate
A live unit event SHALL preserve existing identities across attribute changes, retain dormant, excluded and archived units with their private memories and assign fresh identities on formation, division or succession. Only a contribution deliberately offered by each origin for the event MAY reach its new peer.

#### Scenario: Publish a reversible change
- **WHEN** the live roster changes
- **THEN** The runtime SHALL validate and durably record the cause and all changes together before publishing them, preserve role coverage and limits, and permit reversal without erasing later independent work.

#### Scenario: Division before a compensating revision
- **WHEN** a person divides a part after a dream and then undoes that dream
- **THEN** the new identity remains and its private memory includes only the selected contribution and its own later work.

#### Scenario: Two peers give way together
- **WHEN** both origins have chosen their contributions and the person applies a permitted succession
- **THEN** both become archived and exactly one fresh peer joins, or all three changes are refused together.

#### Scenario: A succession is reversed
- **WHEN** the person reverses a still-current succession
- **THEN** both origins return with their previous identities and memories and the successor is archived.

### Requirement: Coupled and outside activation

Standing coupling SHALL derive activation from a bounded snapshot of current evidence without exchanging messages or delegating work. Effects on or from a declared outside party SHALL use recorded conversation events alone. The runtime SHALL expose applied rules to the person without sending private source material, inferring a condition or assigning control to a model.

#### Scenario: A reciprocal pair

- **WHEN** two coupled units report activation in a scripted turn
- **THEN** the same initial evidence yields the same adjusted values and events in bounded work, without a peer message.

#### Scenario: A person as a party

- **WHEN** a fixture mode arranges a unit towards the person
- **THEN** recorded input and a completed reply can affect the pattern, while unobserved traits and private prompt text stay out of its state.

### Requirement: Conflict standing outlives focus

A conflict SHALL identify the participants and matter and retain its standing across turns and, when declared, sessions. The runtime SHALL apply an allowed ending only once, based on the relevant participants' recorded actions. No expiration of focus or absence of a permitted ending SHALL settle a conflict or fail the turn.

#### Scenario: The declared ending

- **WHEN** the required evidence of agreement, mutual confrontation, a unilateral limit or a distinct third position is recorded
- **THEN** only an ending declared for this matter can close it, and replay cannot close it twice.

#### Scenario: An open matter

- **WHEN** a shared conflict has no declared ending and the relationship's speaking focus expires
- **THEN** a later session observes the matter still open without a fabricated conclusion or failure.

### Requirement: Private reported states

A mode MAY explicitly let an identity read a bounded window of its own past modeled state. The actor grant MUST enforce the named identity, project, mode, view and visibility rules before reading. The runtime SHALL account for those rows in the request budget and keep the timeline out of peer history, public conversation, activity records and inherited directory context.

#### Scenario: Withheld reports

- **WHEN** the same identity requests context under an authorized and a withheld grant
- **THEN** its prior reports can enter the first request only, and neither request includes another identity's timeline.

### Requirement: Selection from declared recent evidence

Only an explicit activation rule MAY read retained reports for selection. It SHALL combine a bounded window of completed evidence in this mode and session with the same participant's current evidence. A missing current report MUST remain absent. The built-in modes SHALL preserve their existing selection and request inputs.

#### Scenario: Different choices for the same turn

- **WHEN** earlier reports and two current reports favor different speakers
- **THEN** a declared recent-report rule can change the choice while a current-only rule continues to rank current reports.

#### Scenario: Ineligible past evidence

- **WHEN** a prior report belongs to a different session, another mode or an interrupted turn
- **THEN** that report contributes no historical weight to the selection.

### Requirement: Reflect on one settled private span

A nonblank successful dream reflection SHALL produce an episode only for new settled turns of that participant in that session, through the candidate's captured history. No other actor's rows, pending work, candidate chatter, compaction or summaries from a parent directory SHALL establish coverage. The existing authorized note context SHALL carry the text within its existing bounds.

#### Scenario: Two dreams follow private work

- **WHEN** a participant writes a summary after two settled turns and later another after the next settled turn
- **THEN** the spans are consecutive across that owner's eligible rows and do not overlap
- **AND** a dream between them with no new settled rows produces no episode

#### Scenario: A participant returns a blank summary

- **WHEN** an owner contributes no usable summary
- **THEN** that owner has no new episode and retains its preceding cursor
- **AND** another participant may independently record its own summary

#### Scenario: A child sees a parent summary

- **WHEN** cascading memory authorizes a parent's episode in context
- **THEN** the text retains the directory label and a child dream cannot change the parent history or the parent's coverage

### Requirement: One participant consolidates its own records

Only an admitted dream participant with a notes grant MAY receive one additional tool-free call to digest its selected private records. The runtime SHALL apply the same actor identity, provider routing, usage accounting, cancellation, context budget and destination checks. Only the selected records may enter that pass as memory.

#### Scenario: A participant has several possible sources

- **WHEN** the participant also has private history, parent notes, shared records, classified items or received mail
- **THEN** the digest request contains only its selected ordinary notes, episodes or earlier digests from one checked location
- **AND** its input and completion do not become ordinary session history

#### Scenario: A personal destination is withheld

- **WHEN** an actor's notes are personal and access is off or the recipient has changed
- **THEN** the unauthorized call cannot run and no project digest substitutes for it

#### Scenario: A digest request fails

- **WHEN** the provider refuses the optional digest or returns an unusable reply during a dream with a recipient for its report
- **THEN** the report names that participant's digest as rejected, no finding is consumed and the other reflections and proposals keep their ordinary outcome

#### Scenario: Cancellation before publication

- **WHEN** a consolidation fails or cancellation wins before promotion is accepted
- **THEN** its digest and coverage remain absent from live memory
- **AND** any ambiguous accepted publication must be reconciled before further mutation

### Requirement: Profile evidence for an authorized turn

The runtime SHALL include only eligible, labelled profile entries within a part's context budget and count eligible omissions. It MUST recheck the selected store, consent and recipient before dispatch. A profile action SHALL preserve its checked author, project and turn. Unreviewed suggestions MUST stay outside ordinary prompts and private tool arguments MUST NOT become reusable project history.

#### Scenario: A mode requires confirmation

- **WHEN** the personal profile holds a pending suggestion, an unconfirmed entry from another mode and a confirmed preference
- **THEN** a reader requiring confirmation receives only the confirmed preference
- **AND** unseen records affect neither the excerpt nor its omission count

#### Scenario: A part suggests a correction

- **WHEN** a reader can suggest a correction but cannot write directly
- **THEN** the proposed change carries the source turn and leaves the current wording untouched
- **AND** an unauthorized or stale target cannot be changed by a guessed reference

#### Scenario: The route changes mid-turn

- **WHEN** the destination changes after a profile read
- **THEN** a follow-up or retry cannot send that material to the new recipient

#### Scenario: Hook authority and private projection

- **WHEN** configured tool hooks rewrite a profile contribution, deny it or return an annotation
- **THEN** the checked hook chain receives the arguments and preserves the tool name and ordinary admission checks
- **AND** project records omit original and rewritten wording, companion text and free-form hook responses while reporting outcomes and annotation omission

#### Scenario: An answer beside a memory call

- **WHEN** a speaker answers and calls a tool in the same completion
- **THEN** the answer stands unless the call is a private or ambiguous memory action
- **AND** text beside such an action is withheld and the speaker is asked once more for its answer

### Requirement: Distinct project and private memory receipts

A profile suggestion permission alone SHALL NOT suppress text beside a current project-only note. For a private or ambiguous memory action the runtime SHALL omit companion text and reasoning and retain only routing for affected memory calls. Historic context without audience evidence MUST use the conservative projection.

#### Scenario: Project-only note with a profile-capable peer

- **WHEN** a peer with only project note targets writes an ordinary project note
- **THEN** its current receipt can keep the text and the project arguments
- **AND** later provider history does not reuse those arguments or companions as fresh evidence

#### Scenario: Memory calls share a completion

- **WHEN** a completion mixes a project note with a private profile proposal or a potentially personal note
- **THEN** the stored call projection and restored provider history omit both sets of note arguments and companion text
- **AND** dispatch still checks the original arguments independently and keeps the call IDs paired with their receipts

#### Scenario: Standalone project consolidation

- **WHEN** a mode grants ordinary profile rights but keeps every note and store in the project
- **THEN** a standalone dream does not acquire a personal store or query its sharing permission solely for the profile
- **AND** Kuru still settles an uncertain write before starting that dream

### Requirement: Private search by a part

A part offered note recording during a turn SHALL be able to request a search under its current grant. Results MUST be bounded data for the requesting part. The runtime SHALL keep query arguments, companion content and returned words out of saved call projections, public events, other actors and reusable receipts. The existing trusted tool hooks remain applicable.

#### Scenario: Different sessions and owners

- **WHEN** a part searches for a past decision
- **THEN** it may find its own eligible notes, summaries and consolidated records with origin information
- **AND** it never receives another part's private rows or another session's raw private text
- **AND** its public transcript uses the same input rewrites as its ordinary provider view

#### Scenario: Explicit recall and current standing

- **WHEN** a part searches a private note stream
- **THEN** the owner checks current visibility before reading wording
- **AND** an explicit search can find aware and unattended items but reveals no words, counts or omissions for implicit, barred, too weak, held or unavailable items

#### Scenario: The permission changed

- **WHEN** the part's grant changes between pages or before opening a source
- **THEN** no withdrawn material can reach the part through an older reference
- **AND** personal material requires a live personal grant, the selected store and approved destination

#### Scenario: A private search uses configured hooks

- **WHEN** a hook rewrites the search or repeats the arguments in an annotation
- **THEN** the effective search still requires checked access
- **AND** recorded results omit the private query and returned words while retaining the tool outcome

### Requirement: Ground formation in public replies

For a selected roster a new position SHALL require an explicit dream and a common quoted proposal in two independent completed public replies by different eligible speakers. Its fixed equal-peer instruction, screened label and received data SHALL remain separate. The identity SHALL bind the project, mode and normalized proposal.

#### Scenario: Two distinct examples

- **WHEN** a permitted participant proposes a name and a recurring quotation in an explicitly requested dream
- **THEN** Kuru checks original public sources in the authorized window and requires separate nodes, speakers and effective requests before forming the position
- **AND** the new peer receives only the admitted attributed quotation and references as formation data, subject to its current notes and transcript grants

#### Scenario: Insufficient or inaccessible support

- **WHEN** evidence is missing, withheld, interrupted, repeated, inherited from a fork, supplied by a private message or unrelated to the proposal
- **THEN** that material cannot support the proposed formation

#### Scenario: No alternate authority

- **WHEN** an ordinary addition, invented internal proof, background dream or substituted instruction attempts formation
- **THEN** the runtime cannot add the position by that path

#### Scenario: Another label

- **WHEN** a second position uses the same proposal in this project and mode
- **THEN** no duplicate identity is created and an archived match has a restore path

#### Scenario: Provider receives a public quotation

- **WHEN** a roster requires public origins
- **THEN** transcript and note records appear as attributed data before the actor history and current messages, outside privileged instructions
- **AND** a tight provider limit omits complete records and accounts for the omitted rows

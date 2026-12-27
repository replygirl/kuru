# mode-visibility-memory Specification

## Purpose
Apply validated mode visibility and memory decisions to runtime context, peer
delivery, private storage and consolidation while preserving mandatory request
material, identity isolation and runtime-owned durable publication.

## Requirements

### Requirement: Effective visibility dispatch preserves mandatory material

The runtime SHALL obtain `VisibilityPolicy::context_sources` for every
provider request, including deliberate, speaking, consultation and dream
requests.

#### Scenario: Build the actor's visible context
- **WHEN** the active visibility policy determines what an actor can receive
- **THEN** It MUST validate the returned sources before any selected private or
  public source is read. Every effective request SHALL retain exactly the current
  explicit input and any required tool receipt, call chain and native
  continuation material even when a policy omits older history or public
  transcript.
- **AND** The runtime SHALL retain typed `ActorPhase` for dispatch,
  accounting and events; policy-provided descriptive phase text MUST NOT replace
  that typed phase. A relationship actor SHALL use only its own relationship
  history and notes plus explicitly supplied member contributions.

#### Scenario: Omitted ambient context remains accounted

- **WHEN** a test-only visibility policy omits public transcript or own notes
- **THEN** the provider request and P7 itemized fit estimate omit the same
  optional material, while current input and receipts remain present and
  durable history is unchanged.

#### Scenario: Missing explicit input is refused

- **WHEN** a visibility policy omits `ExplicitInput` for an actor request
- **THEN** the runtime refuses before the private read or provider dispatch.

### Requirement: Visibility delivery decisions precede peer effects

The runtime SHALL check the actor's knowledge, the existing Peering decision and `VisibilityPolicy::allows_delivery` before enqueuing peer mail or reporting delivery. An unknown or hidden name MUST receive the same unknown-or-ambiguous refusal. A known and forbidden peer MUST retain its truthful refusal. A refusal MUST NOT enqueue mail, invoke a recipient provider or weaken P6 permission enforcement.

#### Scenario: Delivery visibility denial

- **WHEN** a test-only visibility policy rejects an otherwise valid live peer edge
- **THEN** no peer event, mailbox entry or recipient provider request occurs.

#### Scenario: Hidden identity and relationship

- **WHEN** an actor's policy excludes a peer from its knowledge
- **THEN** that actor sees no peer in its roster, relationship members or name, ID and role lookup. The hidden peer does not make a visible match ambiguous.

#### Scenario: Anonymous delivery

- **WHEN** a flow is permitted but the recipient lacks knowledge of the sender or route
- **THEN** the delivery carries the admitted content without the hidden attribution and the person's record retains the true sender.

#### Scenario: Consultation and speaking contributions

- **WHEN** peer mail, the return path of a consultation or a member's contribution is hidden from the speaking identity
- **THEN** that identity receives no such content through the corresponding input, receipt or private append, even if the flow policy selected the recipient.

### Requirement: Effective memory namespace and state dispatch

The runtime SHALL validate and consume `MemoryPolicy` identity, transcript and
state-key decisions before each corresponding actor spawn, private history or
note read/write, public transcript checkpoint/read, topology read/write, dream
candidate operation and dream undo.

#### Scenario: Resolve private memory for an actor
- **WHEN** a part or relationship needs its namespace or stored state
- **THEN** It MUST reject a namespace that crosses an
  identity's private scope before the read or write. A selected profile SHALL
  remain paired with its state through existing candidate, uncertain-write,
  reconcile and publication handling. Built-in namespace strings and four-mode
  behavior SHALL remain byte-equivalent.

#### Scenario: Distinct private namespace survives lifecycle boundaries

- **WHEN** a test-only memory policy selects a valid distinct suffix for one
  identity
- **THEN** its private notes and history use that namespace through reopen,
  candidate abandonment or promotion, retirement and undo without exposing
  another identity's material.

### Requirement: Runtime-owned validated consolidation plan

Before every dream, the runtime SHALL call `MemoryPolicy::consolidation_plan`
with the actual active parts and validate the result against that topology.

#### Scenario: Evaluate the proposed consolidation
- **WHEN** a mode supplies a plan for the runtime to apply
- **THEN** The
  plan participants MUST be a unique ordered subset of live active parts; its
  prompt and descriptive phase MUST be nonempty; and its
  `max_proposals_per_part` MUST NOT exceed two.
- **AND** The runtime SHALL consume the
  returned participant order, prompt, phase and limit while retaining typed Dream
  phase, P7 accounting, dream-only tools, candidate writes, promotion,
  reconciliation, cancellation and compensating undo ownership.

#### Scenario: Restricted ordered dream plan

- **WHEN** a test-only memory policy selects a proper ordered subset of current
  active parts with a bounded proposal limit
- **THEN** only those parts receive dream requests, work is assembled and results
  associated in plan order under the existing parallel budget, and candidate
  promotion and abandonment retain their existing behavior.

#### Scenario: Invalid dream plan is refused

- **WHEN** a consolidation plan repeats, names an inactive part, exceeds two
  proposals per participant or has blank prompt or phase text
- **THEN** the runtime refuses before any dream provider request or candidate
  mutation.

### Requirement: Effective policies govern compaction source and summary continuity

Before reading a compaction source or a settled compaction summary, the runtime SHALL obtain and validate the selected mode's effective visibility and memory-policy decisions for that exact actor phase and namespace.

#### Scenario: Choose history for compaction
- **WHEN** Kuru determines the effective source and prior summary for an actor
- **THEN** Automatic and manual compaction MUST summarize only policy-admitted raw current-session history. Later ordinary requests MAY include current-session or cross-session cursor-selected context summaries only when policy admits that summary namespace.
- **AND** Policy admission MUST NOT convert producer-private reasoning summaries, including operation-attributed Compact sidecars, public transcript rows, notes or another actor's raw history into compaction source.

#### Scenario: Policy omits history or cross-session summaries
- **WHEN** a test policy omits an actor's raw history or cross-session summary continuity
- **THEN** compaction refuses or excludes that source before reading it, and later context contains neither omitted summaries nor a fallback namespace.

#### Scenario: Policy changes after snapshot
- **WHEN** effective policy or actor namespace changes after a source snapshot but before publication
- **THEN** revalidation prevents publication under stale authority and leaves the previous summary/cursor projection usable.

### Requirement: Part memory operations require request-scoped authority

Kuru SHALL resolve opaque namespace capabilities from validated mode data and bounded recorded inputs. Profile, engine and actor checks MUST reject foreign private sources and mismatched grants before provider dispatch or usage. Part operations SHALL use the capability to select their own memory and only authorized declared stores. The person retains inspection access.

#### Scenario: Separate readers and writers

- **WHEN** one actor may write a declared store and another may read it
- **THEN** the first may record an entry, the second sees it, and neither gains the reciprocal right or access to the other's private notes or history.

#### Scenario: Recorded state withdraws access

- **WHEN** a declared rule begins withholding a source or flow after a recorded session turn count
- **THEN** later requests use the new decision, identical recorded inputs replay it, and no stored rows or earlier admitted history are deleted.

#### Scenario: Withheld source is absent throughout request assembly

- **WHEN** the selected actor cannot access a source
- **THEN** the source is excluded before the read, fit estimate and provider request. Automatic and manual compaction and their published summaries cannot introduce it. Current inputs and required receipts stay present.

#### Scenario: A forged binding reaches an actor

- **WHEN** an actor receives a capability that disagrees with its identity, namespace, scope, session, phase, memory view or selected sources
- **THEN** it refuses the work before dispatch, usage recording or private access.

### Requirement: Withholding evidence belongs to the person

Each turn SHALL make a content-free record of withheld sources and flows available to the person, including which actor, kind and rule were involved. The record MUST stay out of conversations and provider inputs. The four reference profiles SHALL preserve their existing source selection, namespace layout, speaker choice and dream isolation.

#### Scenario: A denied source contains a unique marker

- **WHEN** the runtime withholds that source
- **THEN** the person's turn record identifies the actor, kind and rule without the marker, and the record does not appear in any part's input or history.

### Requirement: Declarative consolidation and development

Modes MAY declare an ordered consolidation plan and deterministic development steps. Kuru SHALL validate static declarations before opening a candidate and the effective plan against that candidate's captured topology before mutation or provider work. Development MUST depend only on declared, bounded, scope-checked observations. Rules MAY select a plan, advance stages and apply checked roster effects. Rules MUST NOT grant authority or raise budgets.

#### Scenario: Replay and scope

- **WHEN** a declared rule evaluates the same observations and earlier stages twice
- **THEN** the selected plan and stages match, including when the condition depends on elapsed time
- **AND** unknown inputs, undeclared authors, invalid stages and malformed or cross-scope findings are rejected before use.

#### Scenario: Inactive participant

- **WHEN** a statically valid effective plan names a part absent from the captured active membership
- **THEN** Kuru refuses the plan before a dream request or candidate write.

#### Scenario: Structured findings

- **WHEN** an authorized part records a declared finding during a turn or a dream
- **THEN** the next eligible evaluation receives a checked structured observation without private prose
- **AND** the runtime rejects undeclared codes and any attempt to supply another actor's identity.

### Requirement: Development remains candidate-owned

A changed development record SHALL be published only with the checked dream candidate. Other policies MAY read committed stages and MUST independently validate their own decisions. Undo SHALL restore affected membership, prior stages, learned values and consumed observations together in one compensating revision when development changes. Earlier membership-only undo, summaries, notes and later conversations MUST remain usable.

#### Scenario: Promotion, cancellation and restore

- **WHEN** an alternate mode stages a development change, with or without a roster change
- **THEN** cancellation exposes no partial state, checked moved-base reconciliation preserves unrelated work and reopening after promotion sees the committed decision
- **AND** undo restores the prior policy decision and active membership without deleting history or dream summaries.

#### Scenario: Reference behavior

- **WHEN** a reference mode consolidates
- **THEN** its participants, order, prompt, phase, proposal limit, offered tools and namespace strings retain their approved behavior.

#### Scenario: Stage and membership advance together

- **WHEN** a stage forms a peer, changes a role or moves a peer into dormancy or archival
- **THEN** all affected data becomes visible only on checked promotion and inactive peers cannot participate
- **AND** undo preserves conversations, later live revisions and archived identities, including when a stage is reached again.

#### Scenario: A reached step no longer fits

- **WHEN** a declared step would exceed the combined roster or disturb an independently changed identity
- **THEN** Kuru MUST keep that track and its effects at their earlier state, record a screened refusal and preserve independent stages, learned values and summaries
- **AND** checked publication consumes each fresh observation once, including one that also qualified a refused step.

#### Scenario: Reject an older checked candidate

- **WHEN** another dream or undo has moved the live development record or observation cursor
- **THEN** rejection MUST still validate the earlier development and cursor against the original checked base of the exact staged completion
- **AND** acceptance continues to require compatible live input while forged evidence or changed candidate identity blocks either decision.

### Requirement: Mode-owned private locations

A validated memory declaration SHALL resolve one distinct history and notes pair per retained identity, including relationships. Grants, actor reads and writes, compaction, inspection and selected deletion MUST use the checked location. Layouts SHALL preserve project and mode scope, public transcript and bookkeeping keys, authorization and exact reference behavior.

#### Scenario: Scoped declarations

- **WHEN** a mode declares separate history and note groups
- **THEN** a round-trip through the declaration preserves both locations, consolidation and store grants, including after reopening.
- **AND** scopes that escape their owner, alias locations or collide are refused before a request or candidate write.

#### Scenario: Continuity under alternate layouts

- **WHEN** a candidate runs under an alternate layout or the user switches modes and back
- **THEN** accepted notes, private history and compact summaries stay with their owners, later turns remain through undo, and the transcript keeps its original location.

### Requirement: Atomic carry-over of a mode layout

Before an affected mode can work under changed locations, the checked writer SHALL validate all retained owners and destinations and move each private namespace, summary and cursor with its layout descriptor in one versioned transaction. No competing session or earlier candidate may publish under the old layout during that change.

#### Scenario: Move on the authorized view

- **WHEN** a layout changes with material from multiple sessions and unattributed history
- **THEN** the current records keep exact owners, signed sequences, roles and session attribution and earlier revisions remain available.
- **AND** requests still omit foreign raw history, unattributed rows and withheld sources, while the person can inspect retained data.

#### Scenario: Refuse an incomplete or interrupted move

- **WHEN** a stored identity or store has no destination
- **THEN** the change refuses before writing and identifies the owner.
- **AND** an interruption before publication leaves the earlier layout and rows in force.

### Requirement: Conditional revision of a part's note

A mode MAY allow a named part to revise a visible current private note after its declared turn threshold. Kuru MUST require the exact current row and original wording and publish one compensating revision retaining historical text. The reference profile SHALL allow no revision and request no notification of a human correction.

#### Scenario: Revise only current authorized wording

- **WHEN** an authorized actor uses a reference from its own current note
- **THEN** its next request sees the revised wording and the earlier revision retains the prior wording.
- **AND** stale references, another owner, a shared entry, private history, a summary, a withheld source and an unauthorized phase or policy cannot be revised.

### Requirement: Experience adjusts the next admitted turn

Each fresh scoped observation SHALL apply at most one declared increment per matching parameter in a dream. A subsequent turn SHALL apply the committed values to current activation and participation within the remaining mode and runtime limits. The runtime MUST NOT treat a learned value as independent evidence of activation, eligibility, permission or authority.

#### Scenario: Repeated observations and a stable roster

- **WHEN** distinct recorded findings increase an activation threshold to its limit
- **THEN** the later speaking decision changes with identical reports and membership
- **AND** another dream without a new finding leaves the threshold unchanged.

#### Scenario: Other restrictions still hold

- **WHEN** learned values interact with a condition, a priority, a dormant actor or an explicit target
- **THEN** all existing admission rules, eligibility checks, precedence and ability limits continue to apply.

#### Scenario: Replayed work

- **WHEN** a person retries an already settled turn after development
- **THEN** the returned events are unchanged and no provider request, movement or repeated observation occurs.

### Requirement: Declared personal durable locations

A mode MAY place the durable notes of named seeded parts or canonical relationships and selected declared stores in personal memory. The runtime MUST validate the declared identities and store grants. A live actor that only reuses an identifier MUST NOT gain a different principal's authority. Project storage remains the default. All conversation histories, state, topology and compaction records SHALL remain project scoped.

#### Scenario: A mode opts in selected records

- **WHEN** a mode places one part's notes and a declared store in personal memory
- **THEN** only the selected part can receive its notes and the store still checks its named readers and writers
- **AND** ordinary private reads cannot follow the personal grant into a fallback project namespace.

#### Scenario: An identity or relationship is not declared

- **WHEN** a declaration names an unrecognized part, store or noncanonical relationship
- **THEN** mode validation refuses the statement before actor work.

#### Scenario: A project supplies a different principal

- **WHEN** a live roster uses a personal owner's identifier for a different part or a relationship with different members
- **THEN** that principal has no access to the selected personal location.

### Requirement: Effective note standing inside an actor grant

Within a checked private note grant the runtime SHALL evaluate declared item standing and influence before selecting prompt material. It SHALL give an unaware unit no hidden content, placeholder, count or revision reference. An implicit item MAY adjust the weight of a visible item of the same holder. The person's evidence MUST name the kind, matched rule and any decisive stage without recording private wording.

#### Scenario: Influence can return

- **WHEN** recorded state lowers an item's influence below inclusion and a later state restores it
- **THEN** actual requests lose and regain the same original content, and the person retains the stored note throughout.

#### Scenario: A stage opens a barred item

- **WHEN** an authorized dream reaches a declared stage, then an undo compensates that stage
- **THEN** the authorized unit sees the item only during the open stage, and the evidence identifies the transition.
- **AND** the previous revision handle grants no right to edit a now-hidden note.

#### Scenario: Same question under different states

- **WHEN** the person repeats a question under different captured conditions, levels or active combinations
- **THEN** the admitted prompt reflects the corresponding memories, and an exact turn retry retains the recorded decision without contacting a provider.

#### Scenario: Source denied

- **WHEN** the notes source is withheld for this request
- **THEN** no item policy opens that source, reveals a matching row or confers a new correction or sharing right.

### Requirement: Separate accounts and authorized handoff

Tying accounts SHALL grant no access to any other holder's wording. A transfer MUST originate as an explicit share. Passing or releasing it cannot edit private notes or change who the units are. The runtime SHALL enforce current voice, visibility, project scope, ability and consent before a handoff.

#### Scenario: Different accounts

- **WHEN** two owners independently record the same subject as lived, known, contradicted or absent
- **THEN** only an eligible record reaches its own holder, showing that holder's account without disclosing another participant
- **AND** an absent account conveys no record or new grant

#### Scenario: Borrow and release

- **WHEN** a holder passes an expressly shared item and the new holder releases it
- **THEN** only the current holder can receive its wording, with the real author and borrowed or unexamined status
- **AND** release leaves the unit active

#### Scenario: A holder cannot grant another author's contact

- **WHEN** the recipient granted contact from a carrier but the mode requires contact and the named author lacks consent
- **THEN** passing the contribution is refused and leaves the current holder unchanged

#### Scenario: Delivery waits

- **WHEN** a directed message has a closed gate
- **THEN** it cannot reach another actor until its recorded gate opens and a recipient already scheduled for work has current authority
- **AND** no extra speaker or provider request is scheduled to release it
- **AND** an already open route reports only queueing, reserving confirmed delivery for a held message committed to the recipient's history

### Requirement: Separate profile capabilities

A mode SHALL declare profile readers and direct writers independently. It MAY grant eligible readers permission to suggest sourced changes or restrict reading to confirmed entries. Access requires checked project consent and a verified recipient. The default MUST grant no profile access. Personal notes, shared stores, speaker selection and profile access MUST remain independent.

#### Scenario: Reader and author differ

- **WHEN** one part has direct writing, another has only reading and a third has neither
- **THEN** the writer may append without prior review, the reader may inspect eligible entries, and the third has no access
- **AND** a part cannot replace a different author's entry

#### Scenario: Active readers

- **WHEN** a mode explicitly names the active roster as readers
- **THEN** the grant includes newly admitted enduring parts and excludes inactive, guest and unrelated identities
- **AND** a changed seeded identity cannot inherit another principal's personal authority

#### Scenario: A project or turn disallows sharing

- **WHEN** personal memory is off, unapproved, revoked, withheld by a rule or unavailable for third-party ingress
- **THEN** no profile access is admitted, irrespective of the declared roster

### Requirement: Composed identity ownership

Kuru SHALL check all retained and new identities before activating a composition. Existing parts MUST retain their member's private storage and membership. Independent parts and relationships across members MUST use the composition's own storage. A dream MUST keep changes on one candidate and promote or compensate affected membership together. Each contribution MUST preserve required roles.

#### Scenario: Existing and independent memories
- **WHEN** a part takes notes under the declared storage choice and its standalone mode runs later
- **THEN** an existing part finds its own notes, an independent part leaves the standalone store unchanged and unrelated histories remain separate.

#### Scenario: Archived or newly formed identity collides
- **WHEN** the resolved membership would use one ID for more than one part
- **THEN** admission fails without merging histories or publishing partial membership.

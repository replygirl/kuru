# mode-policy-contract Specification

## Purpose
Define the four existing modes as validated, independently callable role, peering, flow, facing, visibility and memory policies while preserving their authored identities and equal-peer runtime behavior.

## Requirements

### Requirement: Six separable pure mode policies

Core SHALL expose independently callable roles, peering, flow, facing, visibility and memory policies for each built-in mode. Work and activation choices are bounded data. Policy operations accept typed inputs and return decisions or plans. They MUST NOT acquire provider, tool-host, memory-store or mutable runtime authority. The runtime retains execution, budgets, permission, private-memory isolation, cancellation and publication authority.

#### Scenario: Four built-in profiles

- **WHEN** each existing `Mode` resolves its built-in profile
- **THEN** all six components exist, validate, and return decisions equivalent to the current built-in behavior without introducing another shipping mode or focus control.

#### Scenario: Independently replaceable decision

- **WHEN** a test supplies an alternative peering, flow, facing, visibility or memory component
- **THEN** its pure operation can produce a different decision without editing another component, while runtime validation can reject an unauthorized result.

### Requirement: Stable authored roles and equal authority

Built-ins SHALL pin their seeds, order, required roles and authored behavior. Deliberate retuning requires an approved mapping, reviewed goldens and reconciliation of any changed stored identity or wording. Every provider seed MUST retain the canonical equal-peer instruction. A silent unit MUST have no peer instruction, private memory or provider invocation. No centre, container or speaking role SHALL grant supervisor, tool, memory or budget authority.

#### Scenario: Persisted seed identity

- **WHEN** an established cast adopts new decision or role guidance without changing its seed instructions
- **THEN** ordered IDs, names, roles and complete instructions still match the original byte pins, and a separate pin identifies the approved changes.

#### Scenario: Deliberate seed migration

- **WHEN** an approved change alters a role, name or seed instruction
- **THEN** identity changes require reversible retirement with private memory and role coverage preserved, and changed wording must reach stored seeds through recorded reconciliation with earlier wording recoverable.

#### Scenario: Invalid profile

- **WHEN** a profile duplicates a seed ID, omits authored order or required-role coverage, grants another identity's private history, or emits an invalid namespace
- **THEN** validation rejects it before activation without relaxing runtime invariants.

### Requirement: Current mode decisions remain expressible

The contract SHALL support active or targeted deliberation, peer messages and work, explicit contributions, active-member relationships, current-turn selection, private history and notes, bounded public context, existing namespaces and candidate-only dreams. Runtime validation SHALL preserve required input and receipts, equal authority, shared limits, permissions, cancellation and persistence before publication. Mode precedence governs target and focus after initial routing.

#### Scenario: Caller target and relationship focus

- **WHEN** a reference profile selects an explicit target or live focused relationship
- **THEN** the same identity wins with the existing reason, including a focused
  relationship with no draft and only explicitly supplied member
  contributions.

#### Scenario: Equal activation

- **WHEN** multiple successful reference drafts share maximum activation
- **THEN** the previous completed speaker wins if eligible, otherwise the first
  eligible authored seed wins, otherwise stable ascending ID order wins with
  the existing reason string.

#### Scenario: Isolated context and dream

- **WHEN** an actor or relationship is invoked, or dreaming requests
  consolidation
- **THEN** the runtime validates and consumes only its own private history and
  notes, the bounded public transcript and explicit inbound content, while
  dream writes remain on the runtime-owned candidate until validated promotion.

### Requirement: Pre-extraction behavior baseline

The repository SHALL retain deterministic baseline fixtures for all four modes before P8/P9 extraction. They SHALL compare representative provider requests, peer/relationship deliveries, speaker and reason, targeting, focus, activation, continuity, cold ties, budget outcomes, public/private context and dream fallback at their relevant runtime layer. Normalization SHALL exclude only incidental generated IDs and timing, not semantic differences.

#### Scenario: Scripted four-mode turn

- **WHEN** each original mode runs its explicit reference policy through the current runtime
- **THEN** assertions capture its seed order, request phases and tools, selected speaker/reason, contribution envelope and durable turn outcome for later equivalence comparison.

#### Scenario: Dream and recovery baseline

- **WHEN** a scripted dream proposal fails, succeeds, or is reversed
- **THEN** the baseline records preserved role coverage, candidate-only writes, stable namespaces and later-history-preserving undo without granting a policy mutation authority.

### Requirement: Explicit relationship proposal origin

The Peering relationship operation SHALL receive an explicit proposal origin:
either a direct User/API origin or a Peer origin carrying its checked live
identity and relationship-member context.

#### Scenario: Identify who proposed a relationship
- **WHEN** the runtime receives a proposal to change a relationship
- **THEN** The User/API path SHALL retain the
  current direct relationship behavior without inventing a peer sender. A Peer
  origin SHALL remain subject to current-participation validation: its proposer
  is a proposed member, or every existing relationship member is proposed.
- **AND** Canonical relationship identity, distinct active membership, and the two-to-
  four member bounds remain runtime-validated.

#### Scenario: Direct user relationship proposal

- **WHEN** a direct user/API request proposes a valid relationship of active
  peers
- **THEN** Peering receives the User origin and may admit the same canonical
  relationship without requiring a synthetic peer identity.

#### Scenario: Nonparticipating peer proposal

- **WHEN** a live peer proposes a relationship without participating under the
  current membership rule
- **THEN** Peering rejects the proposal before relationship publication or
  durable state mutation.

### Requirement: Mandatory explicit input and bounded consolidation validation

Visibility-source validation SHALL require `ExplicitInput` exactly once in an
actor request plan and SHALL continue to reject another identity's private
history or notes.

#### Scenario: Validate material for consolidation
- **WHEN** a mode supplies input or a consolidation decision
- **THEN** Consolidation-plan validation SHALL accept a unique ordered
  subset of the actual live active parts, require nonempty prompt and descriptive
  phase text, and bound each participant to at most two proposals. It SHALL run
  against the actual topology on every dream; it MUST NOT infer validity from a
  profile's seed list.
- **AND** Built-in plans SHALL retain their exact participants,
  prompt, phase and two-proposal ceiling.

#### Scenario: Alternate live subset

- **WHEN** an alternate memory policy returns a unique ordered proper subset of
  the actual active parts
- **THEN** validation accepts that plan without changing the built-in plan.

#### Scenario: Missing input or invalid participant

- **WHEN** a source plan lacks `ExplicitInput`, or a consolidation plan repeats
  a participant, names an inactive identity, has blank text or exceeds the
  proposal ceiling
- **THEN** validation rejects it before the runtime reads context or starts a
  dream request.

### Requirement: Independently declared mode statements

Built-in and authored mode policies SHALL resolve from one serializable declaration with named statements on the roles, peering, flow, facing, visibility and memory axes. Each statement SHALL independently distinguish a value, explicit none and omission. Every omitted choice MUST name its applied default in inspection. An explicit none SHALL have defined behavior or be refused. Resolution SHALL preserve every applicable runtime invariant.

#### Scenario: Three distinct standings

- **WHEN** a declaration supplies one value, explicitly declines a second option and leaves a third unstated
- **THEN** inspection preserves those standings and names the third option's default before and after serialization.

#### Scenario: Preflight across policy axes

- **WHEN** independent statements on several axes violate supported choices or runtime rules
- **THEN** one preflight reports all refused statement paths with stable rule names and their origins before activation, session creation or inference.

### Requirement: Human account of disputed choices

Inspection SHALL retain a statement's sources, grounds for contest and declared departure from a framework due to a named rule. A disputed choice SHALL be individually replaceable subject to the same preflight. Claims SHALL NOT enter prompts or influence policy evaluation. An active mode SHALL identify defaults and departures in its event trace without exposing account text.

#### Scenario: Replace one claim

- **WHEN** an author replaces a disputed statement
- **THEN** every unrelated statement and account remains unchanged and an invalid replacement cannot activate.

#### Scenario: Activate a profile with a default and a departure

- **WHEN** the runtime executes under that profile
- **THEN** the event stream identifies the default and departure and no actor receives claim text.

### Requirement: Scoped memory in mode declarations

The reader SHALL support the same shared stores, visibility rules, consolidation plans and development tracks as a validated profile. It MUST reject inconsistent explicit proposal limits and identify independently invalid statements before activation.

#### Scenario: A time-limited restriction

- **WHEN** a serialized declaration withholds a shared store from its reader for a completed-turn interval
- **THEN** the reader loses access for that interval, the request omits the contents and access returns afterward without deleting the store.

#### Scenario: Multiple invalid choices

- **WHEN** invalid store recipients, visibility subjects, consolidation limits and development conditions are declared together
- **THEN** preflight identifies all affected statement paths and releases no profile.

### Requirement: Declarative equal-peer work

Each flow SHALL expose independent, closed, serializable choices for order, symmetric workspace tool participation, handoff destinations and relative use, worker limits, result routing, speaker contributions and background command result and takeover access. Defaults SHALL permit every built-in part to act under runtime permissions and use peers only. Validation MUST reject standing tool privilege, supervision, invalid worker limits and invalid handoff weights by statement before activation.

#### Scenario: Peer work by default
- **WHEN** a built-in mode uses the default declarations
- **THEN** every active participant has the same opportunity to use permitted workspace tools, can ask an eligible peer for work and receives no worker authority.

#### Scenario: Explicit worker preference
- **WHEN** a mode describes workers only or mixes workers and peers with declared weights
- **THEN** round-trip serialization preserves the choice and the runtime offers only those selected destinations.
- **AND** the handoff ceilings round each positive share up and both destinations draw from the same tool cap, including a cap of one.

#### Scenario: Invalid privilege or routing
- **WHEN** a declaration attempts a standing exclusive tool role, invalid weights, supervisory authority or an unknown field
- **THEN** loading or validation fails and no profile with that authority becomes active.

#### Scenario: Future background work
- **WHEN** a profile declares which other peers may receive background results and which may take over a command
- **THEN** these independent choices retain their values through serialization without activating a command service.

#### Scenario: A limited worker mode

- **WHEN** a declaration permits workers and specifies `work.workers` as positive depth and direct fan-out up to three and four respectively
- **THEN** both limits survive resolution and round-trip serialization
- **AND** a lower bound of zero, a value over the runtime limit or an unexpected field fails preflight at that statement

#### Scenario: Limits without a destination

- **WHEN** a mode specifies limits and still permits only peers
- **THEN** the runtime offers no delegation tool to its parts

### Requirement: Eligible speaking identities and facing dynamics

A profile SHALL declare eligibility independently of its facing dynamic. Peer ranking, continuity, designated identity or role and a mode-supplied policy MUST share runtime admission and existing work and visibility checks. Continuity MUST require evidence from the current turn. Roles and fallback references SHALL resolve against the roster before activation. A speaking selection MUST NOT grant extra permissions or authority.

#### Scenario: A previous speaker remains relevant

- **WHEN** a resumed session has a previous speaker within the declared continuity margin of the current maximum
- **THEN** that identity can continue, a stronger signal outside the margin can replace it and an interrupted turn cannot publish a new previous speaker.

#### Scenario: Designated speaker availability

- **WHEN** a flow requests no draft from a live designated speaker
- **THEN** the speaker may speak through its authorized sources without fallback.

#### Scenario: A required draft fails or a speaker retires

- **WHEN** a designated speaker is no longer live or fails a contribution the flow requested
- **THEN** an eligible declared replacement may speak with a reported fallback, and otherwise the turn names the unavailable speaker and refuses before a speaking request.

### Requirement: Single selection evidence

Every dispatched speaker choice SHALL emit exactly one speaker-selection event containing the dynamic, fired rule, any fallback and available activation. Completed outputs and journal replay MUST preserve those choices. Hook stops SHALL remain live hook observations without a dispatched selection or interrupted turn trace.

#### Scenario: A stopped selection

- **WHEN** a hook stops an eligible choice
- **THEN** the hook event identifies the speaker and no selection or speaking request follows.

#### Scenario: Independent work choices

- **WHEN** a serialized declaration selects a direct order and a restricted work policy
- **THEN** the same work limits apply during selection and speaking and invalid work statements are refused before activation.

### Requirement: Independent Codex choices have no execution authority

A profile MAY declare a model and effort per identity for the Codex subscription route. The runtime SHALL resolve a person's specific choice first, then a mode declaration, then any applicable deliberation tier, then the project selection. The four built-ins SHALL initially declare none. Another actor's selection, provider output or an API-key route MUST NOT supply a Codex override.

#### Scenario: Ordered explicit selections
- **WHEN** a part has both a mode declaration and a personal choice
- **THEN** its requests follow the personal choice. Clearing that choice reveals the declaration and removing both exposes the remaining defaults.

#### Scenario: Membership and route isolation
- **WHEN** a person switches modes, a dream adds a part, a relationship speaks or the provider changes
- **THEN** requests use only the applicable choice for the current identity and route. A relationship never inherits a member's selection.

### Requirement: Mode-specific relationship decisions

Each admitted relationship kind SHALL have a validated membership rule, bounded instruction, contribution presentation, member sides, address constraints and lifecycle. The runtime MUST refuse invalid declarations, substituted proposals and invalid attributions before dispatch. Only actual visible contributions may enter the relationship request, preserving attribution when identities are visible and preserving anonymity otherwise.

#### Scenario: Presentation and isolation

- **WHEN** the mode selects a kind with a distinct instruction and member presentation
- **THEN** the real request uses that instruction and presentation, and includes neither unrelated contributions nor any member's private history or notes.

#### Scenario: Invalid edge

- **WHEN** a mode supplies an invalid instruction, membership, direction or contribution
- **THEN** the invalid decision cannot authorize a request or a new relationship.

### Requirement: Mode-owned deliberation

A mode MAY select all, a shortlist or facing-only, and may declare one alternate shape triggered by session usage or a saved preference. Only the declared condition SHALL change the shape. A shortlist MUST state a positive limit, its scope, how an omitted part returns or remains held until addressed, and its late-join policy. Existing modes SHALL keep their original work order and behavior in the absence of new declarations.

#### Scenario: An incomplete or contradictory declaration
- **WHEN** a mode omits a shortlist return rule, requests zero places or requires both direct work and preliminary drafting
- **THEN** the mode is refused before provider execution.

#### Scenario: Shape changes are local to the mode
- **WHEN** a saved choice changes or usage crosses a threshold between turns
- **THEN** a declared matching condition can select its alternate. An unrelated mode keeps its original participation and never incurs a separate model call for the decision.

### Requirement: Kinds, centres and containment

A profile SHALL support person-like parts and declared state, process or drive units with a bounded degree and effect, and SHALL distinguish an optional peer voice. It SHALL admit a member centre, an outside centre with a degree, or no centre for the roster and for a contained group. Each unit MUST have at most one parent. A centre MUST NOT grant authority. Invalid kinds, cyclic containment and requests to combine private histories MUST be refused by statement and rule.

#### Scenario: Round trip

- **WHEN** a profile with a voiced part, a state and an external centre is serialized and restored
- **THEN** the state retains its degree and influence, the centre remains outside membership and no actor or storage authority is conferred by either designation.

#### Scenario: Forbidden structure

- **WHEN** a profile claims control for a centre, tries to merge histories or introduces a cycle
- **THEN** validation refuses the relevant declaration before activation.

### Requirement: Separate profile and common prompt versions

Kuru SHALL identify each resolved mode by a deterministic SHA-256 of its declaration, resolved choices, instructions and named compiled policy revisions. It SHALL compute a separate SHA-256 for shared prompt wording. An optional author label MUST accompany the digests and MUST NOT substitute for them. The version SHALL stay outside serialized parts and model requests.

#### Scenario: Editing one mode

- **WHEN** a declaration, default, role set, part instruction, relationship rule, part model or effort, or dream prompt changes
- **THEN** the mode digest changes even with the same label and the common digest stays fixed

#### Scenario: Compiled behavior changes

- **WHEN** a named compiled policy's behavior golden changes
- **THEN** its existing revision fails the guard and adopting the new revision changes the mode digest

#### Scenario: Editing a shared rule

- **WHEN** the common peer rules, deliberation, speaking, consultation or compaction prompts change
- **THEN** the output of the shared digest changes across modes while the profile digest remains independent

#### Scenario: Project instructions are separate

- **WHEN** only project instructions or skills differ
- **THEN** neither digest changes and request composition retains its existing prefix boundary and private context rules

### Requirement: Declared live membership events
A mode SHALL declare a closed set, additions in known roles or permission to form new roles. It MAY declare bounded named events to form or divide a unit, revise a name, role or standing, or replace two consenting parts with one successor. The declaration SHALL reject instructions to join private histories and name the offending statement and rule.

#### Scenario: A mode allows a fresh role
- **WHEN** an open set declares a screened formation in a previously unknown role
- **THEN** the declaration retains the event and role across a round trip.

#### Scenario: An event attempts to combine histories
- **WHEN** an event asks to join the two participants' private memories
- **THEN** validation names the event and the rule against combining private histories.

### Requirement: Bounded guided exercise declarations

A mode SHALL be able to declare exercises using ordered steps, bounded repeats, optional entries and a checked return to an earlier step. The statement SHALL round-trip as data and expose an empty default. The contract SHALL name the broken rule for malformed scope, bounds or transitions. Built-in modes SHALL contain no exercise content without explicit approval.

#### Scenario: Conditional progress

- **WHEN** a step's entry condition is unmet
- **THEN** the runtime skips that optional step or returns to its earlier declared destination within the same total bound.

#### Scenario: Invalid return

- **WHEN** a declaration requests a forward return or a cycle without intervening work
- **THEN** resolution refuses the exercise statement before any actor request.

### Requirement: Whole-system conditions and pace
A mode MAY describe a bounded quantity with session or shared scope, declared signal sources, ordered zones, frame choices and independent activation paces. These SHALL remain separate from any actor or authority. An invalid grant or an inconsistent statement SHALL be refused by statement and rule.

#### Scenario: Declaration removes abilities
- **WHEN** a fixture defines zones with different limits and a frame whose identity is hidden from peers
- **THEN** serialization preserves its limits, signal interpretations, restrictions, pace and visibility.

#### Scenario: Condition attempts a grant
- **WHEN** a declaration claims that a condition can confer an ability
- **THEN** validation names the statement and rejects the attempted grant before a turn.

### Requirement: Adopt authored wording by identity at launch

Kuru SHALL compare stored membership to the selected definition without mutation and adopt changed authored instructions in one checked revision on launch. Adoption MUST preserve stable IDs, memories, live edits, standing, dream additions and earlier history. An admitted session SHALL use its own definition for provider requests despite later adoptions. Dream undo SHALL preserve the adopted wording.

#### Scenario: Earlier pool

- **WHEN** stored parts carry different instructions for the same stable IDs
- **THEN** inspection identifies the differences without writing
- **AND** launch records one conditional membership update under the active generation, with no adoption write on a repeat launch
- **AND** an unchanged resumed session contributes no duplicate checkpoint, while new sessions and changed projections still persist

#### Scenario: Roster changes

- **WHEN** an authored part was renamed or retired and a dream added a replacement
- **THEN** adoption updates only the matching original's instruction, keeps its name and standing and preserves the added part's exact bytes
- **AND** undo restores the previous roster with the adopted instructions

#### Scenario: Two generations

- **WHEN** an earlier session continues after another launch adopted a different instruction
- **THEN** requests from both parts and relationships keep each session's admitted wording and writes retain its generation
- **AND** an older reload cannot undo a later adoption

#### Scenario: Racing change

- **WHEN** membership changed since the checked comparison
- **THEN** no stale roster can be installed
- **AND** launch accepts an already completed adoption or reports the conflict without blindly retrying it

### Requirement: Declared expression and passive perspective
A mode MAY label a silent influence as pressure, image, mood, disturbance or inhibition, describe how a public voice speaks, declare a face and distinguish observation of process from observation of public content. It SHALL preserve the effective actor and make every influence inspectable by the person. Inconsistent identities, invalid amounts and a request to hide a driver from the person SHALL be rejected by statement and rule.

#### Scenario: Visible influence
- **WHEN** a silent pressure and a public face are round-tripped through a declaration
- **THEN** their checked effects, strength, targets, degree of concealment and speaking rule are preserved.

#### Scenario: Hidden driver
- **WHEN** a statement requests suppressing the driver record from the person
- **THEN** resolution rejects the statement and names the violated rule.

### Requirement: Declared arrangements among equals

Modes SHALL independently express an order of opportunities, groups, directed pairs, distances, strengths that change with events, coupling and outside parties. These declarations SHALL round-trip as data with named empty defaults. Invalid references, overlapping ranks, cycles, out-of-range strengths and requests for standing command SHALL identify the statement and rule. No arrangement SHALL transfer authority.

#### Scenario: A circular order or a commanding rank

- **WHEN** a mode repeats a unit in two tiers or asks a unit to direct another
- **THEN** resolution refuses that statement and a request for standing command identifies the equal-peer rule.

#### Scenario: Declarations survive storage

- **WHEN** a fixture declaration is serialized and read back
- **THEN** it resolves to the same checked arrangement, while modes omitting those choices keep their former behavior.

### Requirement: Mode-named interactions among equals

A mode SHALL be able to name its own relationship kinds alongside or in place of the defaults. The contract SHALL retain the chosen name, side, direction, membership bounds, combination, conflict endings and consent rules on round trip. A declaration attempting standing command or a false contribution record MUST be refused by statement and rule.

#### Scenario: Three participants and two sides

- **WHEN** a fixture admits its own directed kind with one first member and two others
- **THEN** the resolved policy preserves that kind, its sides and allowed direction on serialization and reload.

#### Scenario: A false record or a superior

- **WHEN** a declaration attempts to impersonate a contributor, change a recorded idea or let a participant command another
- **THEN** the refusal identifies the offending statement and the applicable truth or equal-power rule.

### Requirement: Checked internal priorities and procedures

A mode SHALL be able to order named matters by a fixed list or measured need and declare a shared procedure over those matters. Its steps SHALL use the exercise bounds, repeats, conditions and returns. Only an exact matter reference SHALL be admitted as a step instruction. No statement SHALL start a personal exercise or grant standing authority.

#### Scenario: Resolve an internal plan

- **WHEN** an author declares eligible voices, their matters and a bounded return
- **THEN** the declaration round-trips with the same order, conditions and shared scope.

#### Scenario: Attempt to supply an exercise instruction

- **WHEN** the mode supplies free text for a step or names an unavailable matter
- **THEN** the runtime refuses the statement and names the violated rule before any actor request.

### Requirement: Independent development standings, roster effects and experience

Modes MAY declare typed misfit and contradiction findings, per-subject stage standings, ordered membership effects and bounded changes to strengths, thresholds, ranges and participation capacity. Kuru SHALL validate declared peers, roles, distinct observations, values and limits before execution. Each rule SHALL have a closed serializable representation and a safe default.

#### Scenario: Independent subjects

- **WHEN** a synthetic mode declares a theme, a pair and a relationship with different stages
- **THEN** their standings round-trip independently including in progress, stalled and reopened
- **AND** applying the same observations twice to the same prior state gives identical outcomes.

#### Scenario: A step would remove the last required role

- **WHEN** a declared stage would leave a required role uncovered
- **THEN** resolution refuses the development statement and names the role coverage rule.

#### Scenario: An unsafe rule

- **WHEN** a declaration requests unbounded increments, a duplicate parameter, an unauthorized observation, private history transfer or a budget increase
- **THEN** resolution rejects it with a named statement and rule.

### Requirement: Checked private item declarations

A mode SHALL independently declare `memory.items` with bounded private note kinds, owner, standing, influence, named transitions and state matching. Omission and explicit none SHALL preserve ordinary recall. A transition MAY depend on recorded input, modeled condition, active units or a validated development stage. The runtime MUST refuse private reading, disguise and unsupported authority with the statement and rule.

#### Scenario: Synthetic round trip

- **WHEN** an author serializes a mode with aware, unattended, barred, weak and implicit items, then resolves it again
- **THEN** the effective decisions, rule names and stage references agree.

#### Scenario: Overreach or unbounded input

- **WHEN** an item rule requests another unit's text, disguise, a clock expiry, an unknown target, a duplicate identity or an out-of-range influence
- **THEN** validation refuses before any provider or storage action and identifies the statement and rule.

### Requirement: Checked accounts and directed transfers

A mode MAY declare ties between accounts of an event or person, carried contributions and conditionally held messages. The runtime SHALL reject attempts to disguise a source or read another holder's private record, naming the statement and rule. With no declarations, shared wording and delayed delivery require no additional work.

#### Scenario: Independently selectable policies

- **WHEN** a mode declares a tie, a carry or a hold independently
- **THEN** writing it out and resolving it again preserves its name, participants, status and condition where applicable
- **AND** silent units may affect state matching but cannot become senders or holders

#### Scenario: Refusal at declaration

- **WHEN** a declaration misattributes the source, requests private access, gives an absent account an item, repeats a slot, names an invalid participant or uses an unknown condition
- **THEN** resolution returns an attributable refusal before admission

### Requirement: Bounded openings, task registers and current bids

A profile MAY independently declare a short per-identity register, invitation preferences, a reasoned current bid, focus on a current tie and passing before reply text. Resolution SHALL refuse unknown subjects, unsupported choices and unbounded declarations with an attributable rule. A reference profile SHALL retain its authored roles and earlier decisions.

#### Scenario: A declaration round trip

- **WHEN** a mode selects an opening preference or a register for a known voice
- **THEN** serialization preserves its effects and choice of sources
- **AND** a new statement participates in the recorded profile generation

#### Scenario: A requested capability exceeds the opening policy

- **WHEN** a mode asks for an unknown peer, extra authority, unbounded cues or an invalid register
- **THEN** validation names the failing choice and rule before any actor runs

### Requirement: Authorship of a public relationship reply

Each relationship kind MAY keep an independent voice, leave the public reply to individual members, or require matching current proposals. For joint speech the approved level SHALL be the smallest positive bid among all current members agreeing on one exact bounded statement for the same relationship. Unsupported declarations MUST fail before dispatch.

#### Scenario: A partial agreement

- **WHEN** two or more members make a joint bid and at least one current member abstains or supplies different words
- **THEN** the relationship has no joint bid
- **AND** their individual bids remain independent

#### Scenario: Agreement before the answer

- **WHEN** all members submit the same statement for this relationship
- **THEN** one candidate may compete at the least of their current joint levels under the ordinary eligibility and voice policy

### Requirement: Terms of agreement

An agreement rule MAY require a specific condition, a compromise naming the aim, limit and remaining question, or a testable alternative. When a rule requires terms the outcome SHALL stay open until all current members have endorsed identical valid terms and any required practical check has been observed. The contract MUST reject incompatible declarations and impossible stored outcomes.

#### Scenario: A different understanding

- **WHEN** two members offer different conditions or only one supplies an aim
- **THEN** the matter remains open and each can revise only its own offer
- **AND** an earlier rule without typed terms still follows its declared endings

#### Scenario: Tested alternative

- **WHEN** a rule requires a practical check and every member agrees on an alternative with a stated test
- **THEN** the record may close only with evidence of an actual check
- **AND** a missing field, an unrelated end action or a forged set of supporting identities cannot supply that evidence

### Requirement: Optional dream digests

A mode MAY request a bounded private digest through `memory.digests`. The declaration SHALL specify a count threshold or a set of fresh finding codes and explicitly choose whether to substitute. An absent or disabled declaration MUST permit neither a pass nor substitution.

#### Scenario: Count pressure

- **WHEN** one participant exceeds the declared number of eligible uncovered records and a second remains at that number
- **THEN** only the first can receive a digest request

#### Scenario: A new checked finding

- **WHEN** a participant records a declared finding during ordinary work
- **THEN** the next eligible dream can use that version once for that participant
- **AND** a rejected candidate leaves the version available

#### Scenario: No declaration

- **WHEN** an existing mode makes its ordinary dream request
- **THEN** no digest tools, source records or calls are added by default

### Requirement: Bounded responses to current work

A mode MAY weight a current bid on a task cue from the person's explicit request or the result of an actual check. A weight MUST name an admitted seed, stay between one and one hundred percent and leave missing bids absent. A result MAY invite one eligible peer under an explicit joining policy. Prior declarations MUST keep their existing choices.

#### Scenario: A requested adjustment

- **WHEN** a matching phrase requests a different emphasis
- **THEN** only supplied weights affect the current bids and no actor is invented
- **AND** an unknown identity, duplicate outcome or contradictory set of triggers fails resolution

#### Scenario: Separate outcomes

- **WHEN** a declaration responds to blocked and successful checks differently
- **THEN** the choices resolve independently and serialize as declared
- **AND** a previously supported late joining policy alone cannot introduce a task invitation

### Requirement: Declared IFS protection and disagreement

The IFS declaration SHALL keep its seven equal voices and four required roles. Each receives distinct working guidance. Initial discussion SHALL ask at most three parts. A protection has a direction, an alliance needs current unanimity to speak, and a polarization requires its members to agree on a concrete shared condition. Inspection SHALL identify the source, the disputed premise and why Self has no authority over peers.

#### Scenario: Inspect a complete mapping

- **WHEN** the IFS declaration resolves and is inspected
- **THEN** every statement is explicit, each seed retains its identity, each register reaches the intended voice and the declaration exposes its source, limits and departure.

#### Scenario: Keep authority in the runtime

- **WHEN** a protector asks to act or a part keeps a concern private
- **THEN** the runtime retains permission checks, spending limits, project isolation and coverage, with no standing leader, implicit disclosure, exercise or external worker.

### Requirement: Bounded standalone mode definition
Kuru SHALL parse one bounded, closed TOML document per standalone mode. Its distinct mode and part identifiers MUST determine stable identities independent of display and location. The file MUST express every supported statement, preserve explicit absence and identify defaults, wrap speaking instructions and satisfy the ordinary validation rules. A refusal MUST identify its source, statement and rule without activating the mode.

#### Scenario: A file expresses a complete profile
- **WHEN** an author names the parts, roles, instructions and explicit policies of a standalone mode
- **THEN** resolution uses the same policies as a built-in, fills omitted choices, keeps explicit absences and prepends the complete equal-peer instruction to every voiced part.

#### Scenario: Unsafe or ambiguous definitions
- **WHEN** a file exceeds a bound, claims a built-in, introduces unknown fields or an invalid policy, or conflicts with a definition of the same identity
- **THEN** Kuru names the affected sources and rejects the definition without granting authority or preventing unrelated modes from working.

### Requirement: Confirmed preferences for IFS peers

The IFS declaration SHALL give each eligible active part the same confirmed-only profile read and suggestion rights. No part SHALL have a direct profile write. The declaration MUST leave project memory locations, per-project consent, recipient authorization and the human decision over every suggestion intact.

#### Scenario: A personal destination is approved

- **WHEN** two eligible parts in an enabled project ask to use an existing preference
- **THEN** both can use the same confirmed preference and suggest a sourced correction
- **AND** no entry awaiting confirmation, including a direct addition from another policy, enters either request

#### Scenario: The project has no active personal grant

- **WHEN** a project is new, personal access is off or the recipient has changed
- **THEN** the part receives neither personal profile material nor a profile suggestion tool
- **AND** project notes retain their original location

### Requirement: Declared Polyvagal task choices

The Polyvagal declaration SHALL retain three equal voiced identities and describe coordination, purposeful action and reducing load as overlapping responses to work. It MUST expose the disputed source account, its limits, the task cues and the register for each voice. It MUST grant neither physiological authority nor access based on a judgment about a person.

#### Scenario: Inspect the shipped profile

- **WHEN** the profile resolves with the established roster
- **THEN** Connection, Mobilization and Conservation have distinct registers and a common invitation, tool and memory contract
- **AND** inspection explains the contested physiological account and the choice to use only observable task context
- **AND** an alliance needs joint support and other relationships leave replies to their members

#### Scenario: A prior project is reopened

- **WHEN** the earlier declaration has a session and an actor's private note
- **THEN** the same identities and role coverage remain available under the new declaration
- **AND** a completed turn retains its answer while current requests can use the new registers

### Requirement: A single exchange on an open matter

A declared relationship conflict MAY set `single_exchange` to true. The option SHALL be available to every mode. An omitted or false value MUST preserve the ordinary limits. An existing declaration that omits the option MUST keep its mode generation.

#### Scenario: A mode limits exchanges

- **WHEN** a relationship declares the option and the mode is serialized and inspected
- **THEN** the effective rule keeps the selected value
- **AND** the policy changes no permission to contact a peer, act on the workspace or settle the matter

#### Scenario: An incompatible value

- **WHEN** the statement uses an unknown field or a non-boolean choice
- **THEN** the declaration is rejected at that statement before any turn

### Requirement: Freudian peers test a consequential choice

The Freudian built-in SHALL use the approved equal triangle of Desire, Reality and Standards. It MUST preserve the three identities, seed wording and order, use distinct versioned guidance, and identify its historical source, disputed model and limits on authority in inspection.

#### Scenario: A decision has competing demands

- **WHEN** the mode resolves at the required roster size
- **THEN** each live part has an independent voice, ordinary work rights and private memory for its own aim, evidence or commitment
- **AND** the current public speaker has no exclusive role, veto, authority to read someone else's history or presumed knowledge of motives

#### Scenario: Relevant memory

- **WHEN** changed evidence or a settled decision can trigger a candidate digest
- **THEN** the actor retains its sources and their original access
- **AND** the shared profile admits confirmed preferences and attributed suggestions by eligible peers only with applicable consent

### Requirement: Jungian peers keep a project interpretation grounded

The Jungian built-in SHALL preserve the five established identities and their order. It MUST identify the interpretive basis and disputed limits of the mapping, grant no authority to infer hidden traits, and give each role its own versioned working register.

#### Scenario: Seeing the competing accounts

- **WHEN** the person inspects the current declaration
- **THEN** Continuity can state the working assumption and Shadow can offer a neglected possibility
- **AND** Interface can communicate a permitted result, Bridge can offer a non-gendered alternative and Collective can suggest a pattern tied to a project source

#### Scenario: A private association

- **WHEN** a member finds a recurring pattern or a possible shared preference
- **THEN** its private source and any later digest retain their original audience
- **AND** a role gives no additional cross-project access or direct profile write, and shared suggestions require human confirmation

### Requirement: Recognizable built-in registrations

Every shipped mode SHALL have a canonical identity across configuration, commands, selection, session storage, the service contract and the public references. The terminal MUST keep unknown identities distinct from all built-ins. An invocation override MUST leave the stored default intact.

#### Scenario: A new built-in joins the inventory

- **WHEN** the core registers a shipped mode
- **THEN** the parser, schema, command choices, picker and wire inventory accept its name
- **AND** the picker, framework guide, command reference and interface reference show its identity
- **AND** a fresh session and its resumed replies use that mode's own members

#### Scenario: Previewing a name the terminal cannot interpret

- **WHEN** a noncanonical or unknown name reaches the view
- **THEN** a neutral label and contour retain the known participants without using a shipped portrait
- **AND** a valid file identity continues to show its own title or identifier

#### Scenario: Inspecting session progress

- **WHEN** the header has room to identify the current session
- **THEN** it shows one turn in the singular and zero or several in the plural

### Requirement: Declared directed questions

A mode MAY choose an exchange on its opening. Its response kinds SHALL identify real answering roles. The declaration SHALL explicitly opt into allowing a repair. An omitted exchange SHALL have no effect on existing behavior, serialization or version identity.

#### Scenario: Checked kinds and roles

- **WHEN** a declaration contains invalid response kinds, no mapping, an unknown role, malformed options or a flow with no deliberation
- **THEN** resolution rejects it before dispatch

#### Scenario: Earlier modes remain compatible

- **WHEN** the opening omits the exchange
- **THEN** no exchange tool or extra request appears and the earlier profile retains its version

### Requirement: Optional public origins for new positions

A mode MAY require a public origin for roster additions. The rule SHALL select an existing voiced role and permit only formations with verified public support. Its absence SHALL preserve earlier mode behavior, declaration encoding and profile identity.

#### Scenario: Incompatible roster

- **WHEN** the declaration is malformed, uses an unavailable role, lacks a second voice, closes the roster or admits an unchecked addition
- **THEN** resolution rejects it before any request

#### Scenario: Ordinary roster

- **WHEN** the rule is omitted
- **THEN** the usual dream policies and live changes remain available and no new tool option is offered

### Requirement: Exchange and situated-position built-ins

Kuru SHALL offer Transactional Analysis and Dialogical Self as complete built-in modes through the same declarative profile path as the earlier modes. Their approved identity seeds SHALL be stable and distinct from one another and every existing role. Current bids, shared budgets, role coverage, ordinary permissions and private memory grants SHALL continue to bind all speakers.

#### Scenario: Transactional Analysis

- **WHEN** a question seeks evidence, a precedent or a desired alternative
- **THEN** the selected exchange can reach Inquiry, Inheritance or Spark respectively and a crossed answer can receive one repair
- **AND** a remaining gap stays open without classifying the person

#### Scenario: Dialogical Self

- **WHEN** Maker, Successor, Counterpart or Witness contribute a situated perspective
- **THEN** a matching bid pair can speak as a temporary coalition
- **AND** a durable position requires a requested dream with independently attributable recurring public examples

#### Scenario: Registration and continuity

- **WHEN** a person selects, configures, resumes or inspects a new mode
- **THEN** its spelling, storage recognition, role names, portrait and behavior match its declaration
- **AND** the earlier casts, their identity and behavior checks and the fresh IFS default remain unchanged

### Requirement: Deterministic whole-profile composition

The core SHALL resolve two or more distinct, bounded member contributions into one complete profile before runtime admission. It SHALL require explicit sources for parts, a provider for each of the six axes and declared precedence for competing choices. The resolved profile MUST pass the ordinary whole-set checks. No model can change its precedence.

#### Scenario: Two role sets share a label
- **WHEN** two part contributors have the same role label
- **THEN** their roles remain distinguishable by member and require separate coverage, and a repeated durable ID refuses the set.

#### Scenario: Resolve a memory-only member
- **WHEN** an explicit axis contribution supplies memory decisions without parts
- **THEN** the resolver retains those decisions without adding a part, borrowing any missing axes or granting access to another member's history.

#### Scenario: Limit an actor's context
- **WHEN** precedence assigns a visibility rule to one named actor
- **THEN** that rule controls its own request alongside the other actors' effective rules within the same turn.

#### Scenario: Combine otherwise valid members
- **WHEN** the total roster, order, centre, access rules, namespaces or consolidation plan violates a mode invariant
- **THEN** resolution names the members and failed rule before a session or provider request starts.

#### Scenario: Explain a combined choice
- **WHEN** inspection or version calculation reads a resolved composition
- **THEN** the declared contributions, precedence, member generations and effective identity policies participate in its record and single profiles retain their previous representation.

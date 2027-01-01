# Architecture

Kuru's native unit is a persistent part in a pool of equal actors. A part owns
its history and can send messages to any active peer. There is no LLM that
owns, directs or summarizes every other model call. The runtime decides when
mailboxes run and enforces resource limits mechanically.

```mermaid
flowchart LR
    U[Chat / CLI] --> R[Bounded runtime]
    R --> A[Part A]
    R --> B[Part B]
    R --> C[Part C]
    A <--> B
    B <--> C
    C <--> A
    A --> MA[(Private A)]
    B --> MB[(Private B)]
    C --> MC[(Private C)]
    A <--> G[Temporary relationship]
    B <--> G
    G --> MG[(Relationship history)]
    R --> P[Provider interface]
    R --> T[Tool host / MCP / A2A]
```

The diagram shows data ownership and routing. The runtime invokes the provider
for each selected actor; actors are logical Tokio tasks backed by model calls,
not separate pretrained models or proof of distinct subjective experience.

## Resolving a composition

`kuru_core::composition` resolves two to eight members into one profile
before a turn. Each member contributes named policies. A policy with more
than one contributor needs a named winner. Visibility can also be assigned
to a specific actor. A partial definition has to supply every choice on
its declared axes. Combining profiles never supplies an omitted choice.

Every contributor of parts chooses existing or separate private storage.
The resolver combines the authored orders, qualifies ambiguous roles by
member and checks the whole roster against the ordinary mode contract. It
rejects repeated identities and layouts that would hide existing notes.
The resolution record includes the contributions, effective policies,
storage owners and member digests. It grants no additional tool authority.

The catalog first captures all definitions and then resolves references.
A composed session pins the resolved generation. Startup checks that pin
before dispatch and each turn retains its selected profile until settlement.
The runtime projects the membership of each `existing` contributor from
one state read cut. It keeps independent parts in the composition's own
namespace. An identity collision or missing role aborts activation before
any write. Changes to the participating rosters commit together against
the observed versions before becoming visible to actors.

Each private write records the composition generation and its contributing
member. History validation follows that generation's storage choice even
when the installed files have changed. A policy-only member cannot claim
a part's write. Standalone receipts keep the original wire representation.

## Mode versions

`kuru_runtime::mode_version` returns two SHA-256 digests for a resolved
profile. Neither enters a model request or a part's serialized identity.

- `profile_sha256` covers the full declaration with any author label and
  claims, named defaults, effective settings, roles, part and relationship
  instructions, declared per-part model and effort, consolidation plans
  including dream wording, and the revisions of compiled policies. It hashes
  a tagged JSON value with sorted object keys. Ordered lists keep their order.
- `prompts_sha256` covers the common peer wording and the templates Kuru uses
  for identity, deliberation, speaking, consultation, consent, public
  exchanges, observation, peer work, notes and compaction. The runtime
  renders these with fixed placeholders. Project instructions, skills,
  conversation content and local provider choices stay outside both values.
  Workspace trust separately identifies project text.

The canonical peer wrapper appears in the shared templates and in authored
seed instructions. Changing it can change both digests. A digest checks
whether supplied wording matches. Recovering the wording requires a stored
copy.

The [policy fixtures](../packages/kuru-core/src/policy/version/revisions.rs)
run representative decisions over a fixed synthetic roster. Each named
revision is the expected digest of that policy's outputs. Extend the fixture
when adding compiled decisions. Review the changed behavior before updating
its digest in [the version contract](../packages/kuru-core/src/policy/version.rs).
The check catches changes to those decisions independently of seed pins.

The runtime binds these digests when it selects a mode and session. The
memory view for an admitted turn carries its turn ID into workers. Dropping a
future clears the caller's turn and keeps the original evidence with any
outstanding work. Each actor receives only its existing restricted view.
Its writer ID and instruction digest follow its tool proposal, so a focus
change during dispatch cannot silently change the author. See
[memory history](memory.md) for the recorded fields.

On launch, Kuru compares the selected pool's authored instructions by
stable ID. It records changed instructions in one conditional membership
revision after checking the workspace. If another writer changed the roster,
Kuru reloads it and checks whether the same adoption completed. A remaining
difference stops launch and leaves the other writer's revision intact.
An unchanged resume skips the redundant session checkpoint.

Older sessions continue to project their own instructions into both part
and relationship requests. They retain the latest stored wording when they
save roster changes, including dream undo.

## Frameworks

Built-in frameworks establish named roles, instructions and initial membership.
IFS includes Self, managers, firefighters and exiles. The polyvagal mode uses
modeled autonomic states. Freudian uses id, ego and superego. Jungian has
archetypal roles. Transactional Analysis distinguishes kinds of questions
and replies. Dialogical Self lets changing positions speak separately
or together. These software interpretations make no scientific or clinical
claims. A role's instructions influence what it notices and proposes,
without granting it authority over other actors.

Stable IDs identify parts. Switching a mode selects a different topology;
provider/model/effort are independent configuration choices. Adding a framework
belongs in `kuru-core`, keeping provider code unchanged.

A mode starts as a [declaration of independent statements](../packages/kuru-core/README.md#mode-statements).
Resolution records the source of each omitted choice and checks all supplied
choices together before activation. The runtime exposes the complete account
for inspection. Only known default and departure names enter a `mode-policy`
event. Sources, disputes and explanations never enter provider requests.
Explicitly stated built-ins with no departures have no notice.

Core resolves a complete declaration for each built-in mode. Roles
supply seeds and coverage rules. Peering admits direct messages and
relationships. Flow selects recipients for deliberation and consultation.
Facing chooses the speaking identity. Visibility admits context sources.
Memory selects namespaces and plans consolidation. Work and activation are
independent declarations in the profile.

A mode can order internal matters after admission and before the final
speaking decision. Priority uses the current roster, eligible candidates
and selection scores. It adds no model call. The person sees the rule
and competing matters. Only the chosen matter enters the speaker's local
instructions.

A shared procedure uses the checked exercise cursor over those matter
names. Its state belongs to the project, mode and digest of the order
and procedure. Each completed ordinal writes an identical marker with
the successful turn checkpoint. Concurrent completions of the same step
therefore count once. A separate stop record preserves the observed step
even if an in-flight answer settles later. A bounded read reconstructs
the cursor on entry and before each new turn. The session carries only a
temporary view. A personal exercise keeps its own consent and cursor.

A membership ID can represent a state, process or drive. Silent units count
toward the part limit. They have no instruction, actor, private namespace,
model route or dream consolidation request. Each active degree may raise or
dampen a voiced peer's activation before selection and history weighting.
An external centre has a degree but occupies no membership slot. A centre
inside the set uses an existing ID. Containment can limit direct contact
without granting access to another member's memory.

The runtime validates these decisions against live identities, actual pending
input and the caller's target before acting. It owns candidate memory, enforces
permissions and budgets, and performs every provider and tool call. A mode
change publishes its profile together with the configuration,
session and selected topology after the mode checkpoint settles and an absent
destination membership is initialized. A refused checkpoint leaves membership
and the selected live mode unchanged.

For each request the runtime asks the validated profile for an opaque
`NamespaceGrant`. The engine and the receiving actor check the project, session,
memory view, identity, namespace, phase and completed-turn count. The actor gets
an `ActorMemory` bound to those coordinates. Its methods derive private history,
notes, same-actor summaries and tool checkpoints from the grant. Relationship
actors have their own private memory. A shared store has a separate namespace
and explicit readers and writers. Only writers see it as a `remember` destination.

Visibility rules can withdraw access for an interval of completed turns.
Withheld input stays out of the read, the request and its fit estimate. Automatic
and manual compaction both require authority over the actor's own history.
Current input, required receipts and the live tool handshake remain mandatory.
Earlier native reasoning is optional and requires its own history row.
Withdrawal affects future access and preserves the original rows and information
already received. It cannot scrub facts a peer includes in authorized prose.

Peer knowledge filters the roster, relationship members and name, ID and role
lookups before matching. A hidden peer gets the same refusal as an unknown name.
Delivery decisions separately govern mail, consultation replies and shared
drafts. The recipient can receive an unattributed message while Kuru retains the
actual sender. Human-only visibility events record the actor, source kind and
rule. No event is injected into the conversation.

These capabilities govern actor requests inside the runtime. The trusted memory
service still validates its normal calls. People can inspect private histories
and notes, and the storage-level read-only account can still read across
namespaces. Actors receive no database credentials. Tool, filesystem and
shell permissions remain independent.

On the Codex route the runtime resolves one model and effort before building
each actor's work item. A personal pair from [configuration or saved
preferences](configuration.md#codex-choices-by-part) wins over an optional
mode declaration. Otherwise the actor uses the project pair. Relationships
never inherit a member's choice. Resolution checks the current mode, stable
identity, unique active name and managed locks. Model output has no path to
change a choice. All phases share the resolver. Its catalog entry supplies
the context window, output limit and price terms. Compaction uses the same
actor model with the separate compaction reserve.

The request builder puts common Kuru rules and reviewed project instructions
before the speaking actor's identity, phase and changing public transcript.
The runtime marks the byte boundary after common instructions. The native ChatGPT
connector renders shared and actor-local instructions as separate developer text
blocks and supplies a cache routing key derived from the shared instructions,
the actually offered tool schemas, model and effort. Changing private context or
actor identity does not change that key; different phase tool inventories retain
separate keys. Choosing different pairs for two parts also separates their
cache keys, even under identical common instructions. The native endpoint rejects the API's explicit cache-breakpoint
field, so Kuru does not send it. API-key requests and callers without a boundary
keep their existing wire shape. Tool schemas use a stable order. Cache reuse is
opportunistic and depends on the selected model and service. Kuru records cache use
only when the provider reports cached input; a matching prefix alone is not a
cache-hit claim.

The memory policy chooses an identity's private history and notes locations.
Both resolve together through `MemoryLayout`. The reference layout keeps
`identity/ID` and `identity/ID/notes` within the project and mode. A suffix
stays below the identity. The grouped layout puts history and notes in two
distinct named groups under `private/ID`. This applies equally to relationships
and retained inactive parts. The runtime checks owner, scope and length before
granting access. Public transcripts, shared stores and bookkeeping keep
separate fixed locations.

The optional `memory.personal` declaration changes where durable notes
and named stores live. For example, a mode can name one seed part in
`parts`, a canonical relationship in `relationships` and a previously
declared store in `stores`. The default is project-only. Each recipient
still needs its existing visibility grant. The runtime checks seed identity
and relationship membership before using the independent store. Retired
parts and a new principal reusing an old ID cannot inherit those records.

Personal names use the data directory's identity, mode and owner or store.
The project layout never moves them. Conversation histories, context
summaries, membership and session state stay in the project. Changing
placement leaves prior rows where they were. A personal append records
the checked writer, mode generation and originating project in its own
revision. Only that store's receipt can settle an uncertain append.
See [personal memory](memory.md#choose-personal-memory-here) for the
project switch, recipient approval and separate removal operations.

A dream with personal summaries stages a companion candidate on the
personal owner. The project log records the companion's identity and
revisions without its contents. After reconciliation each owner checks the
exact open branch and base under exclusive admission. A private decision
record in the shared data directory binds both instances to the same
publication. Native locks exclude direct inspections and maintenance. An
owner checks its admission state in memory on each ordinary request.

Preparing alone cannot authorize promotion. Once the decision commits,
both owners keep ordinary requests out until each target is proved on
main. A replacement owner reads the decision before serving requests.
Recovery checks the original stores and promotion evidence, completes
only outstanding transitions and releases admission. Missing evidence
keeps the stores closed to ordinary work.

At profile admission, a changed layout requires the sole session driver and
no pending dream. The memory owner checks membership and layout versions and
validates each stored location. It moves the affected message namespaces and
rebinds summary IDs and cursors with the descriptor in one Dolt revision.
The store preserves sequences, session attribution, original source revisions
and prior wording. An unplaceable owner or populated shared store stops the
move. Interrupted work follows ordinary mutation receipts. Inspection uses
the published descriptor. A move grants no new visibility.

A mode can grant `revise_note` to named parts after a completed-turn threshold.
An eligible speaking or deliberating part receives a reference alongside each
visible personal note. The checked writer verifies the driver, owner,
location, sequence, role and earlier text before replacing it. A competing
edit invalidates the reference. Shared entries, summaries and private history
are outside this operation. The reference mode policy grants no note revision
and requests no notification of human corrections.

Human edits reuse this transaction with a separate author, for any retained
part or relationship. An edit marker binds the logical owner, signed sequence,
active wording digest, author and prior revision. Only an opted-in owner with
notes access reads these markers in a bounded batch. The explicit edit history
joins the main log with the marker and message changes at the same parent.
This preserves earlier wording across moves and excludes merge copies.

Memory selects checked identity namespaces, transcript and state keys, and each
dream's consolidation plan. The runtime validates those paths against the actual
project and identity before use. Actor tasks follow the namespace of the
published profile, including after mode changes and reconciliation.

## How work moves

Most requests start with deliberation. IFS addresses an individual directly
without generating drafts. A profile can also choose among eligible
recipients without generating drafts. Every built-in
part can propose permitted workspace and MCP operations during deliberation,
while working for a peer or while speaking. A profile may turn workspace
participation off for everyone. The declaration cannot name an exclusive
tool holder or a supervisor. Configured outbound `a2a_send` follows the same
workspace participation rule in all three phases. Each send requires the
alias permission and spends one call from the shared turn allowance.

The deliberation instructions remind peers that tool calls draw from one
budget. They encourage each peer to contribute distinct work and usually
leave routine actions for the speaking phase. This guidance preserves
early work by any eligible peer. The speaking identity can use results
it has already received. Private receipts stay with their owners.

The flow resolves participation before any draft request. All preserves
the initial flow, including an explicit target. A shortlist admits at most
`k` actors initially or across the whole turn, as declared. Facing-only
uses eligible recipients without manufacturing a draft or current report.
Only an explicit mode condition can change the shape between turns.
A `participation` record preserves the choice, reason and asked and
skipped IDs. Further records name each new actor and its admission cause.

For a shortlist, direction comes first. The mode can prioritize active
relationship members and allow new relationships or approved waiting mail to
invite skipped actors. Other inputs include misses under this shortlist,
allowed prior activation with its age, the previous speaker, authored order
and identity. Misses are session-local. A held part returns when addressed or
after a declared number of shortlist misses. A repeated opening can give up
one ordinary invitation to the peer waiting longest. Focus, waiting mail and
a required speaker retain priority. A no-draft turn or one addressed to
somebody else leaves the count alone. A member invited by a new
relationship reads the request before its waiting mail. A skipped part gets no
draft prompt and keeps its private memory and accepted messages. Explicit peer
tasks count against a whole-turn limit. Advisory consultation uses the shared
action budget without occupying a drafting place. See the
[mode statements](../packages/kuru-core/README.md#mode-statements).

Each request resolves its own model and effort before context fitting
and pricing. Personal and mode-specific choices outrank the optional
[Codex draft tier](configuration.md#codex-deliberation-tier). A nested
compaction uses the ordinary selection even inside a tiered draft.
Changing model or effort separates the prompt cache keys.

The runtime captures the tool catalog once per turn. It settles proposals
from a parallel round in stable actor and call order. Calls share permission
checks, hooks, instruction review, cancellation and the turn's tool count.
Independent reads may run together. Mutations run serially. A new path-specific
instruction invalidates outstanding proposals from the earlier view across
the entire round. Each affected part can replan with the new instructions.

`peer_send` delivers a message during deliberation or requests one advisory
response while acting. `peer_work` asks an active part to perform an explicit
task. That part can act and ask another part for work. Each transfer and tool
call consumes a slot from the same turn allowance. The runtime suspends
continuations as data, releases provider permits and finishes each job's
nested tasks in call order before resuming it. Even a cycle can make progress
at concurrency one.

An optional `exchange` in an opening allows one directed question
during deliberation. The addressed role receives the question and an
opaque receipt as private mail after checks in both directions.
An answer of the requested kind returned to the asker closes the question.
A switch of kind or destination keeps the question open. If authorized
and requested, the first such answer returns the same question to the
respondent with a new receipt. Only the respondent can use it.
Neither the initial question nor its repair adds a round or bypasses
ordinary authority. New instructions or steering retire the pending
receipt. An unanswered request cannot carry over to the next turn.

Built-ins return results to the requester. A profile can instead deliver them
to the selected speaker. A change of speaker leaves requester-only mail in the
requester's private history. Built-ins give the speaker its own draft or a
relationship its members' contributions. A profile may omit drafts or select
among authorized contributors after notifying them. The runtime checks genuine
drafts, membership, permitted routes and visibility. The encoded array is
bounded to 32 KiB and each item to 8 KiB including any permitted attribution.
A clipped draft fills its share. A draft without room is left out, and its
`peer-work` record says `omitted`. An anonymous delivery still retains the
sender in the runtime. A `peer-work` event and the completed journal retain
sender, recipient and movement. Tasks, results and advisory replies also carry
the shared action number. These records omit the bodies.

### Temporary workers

A [mode that enables delegation](configuration.md#worker-handoffs) can
offer a part the `delegate` tool. The runtime checks the original offer,
permission and current provider before starting a worker. The caller
releases its provider slot first, so a single slot suffices. The worker
receives the brief and applicable user and project instructions on a fresh transport with
the caller's provider, model and context budget. It has no part history,
personal memory, roster entry, relationship, speaking turn or question tool.

From the initiating part's actual offer a worker can use native file,
search (`grep` and `glob`), language server, shell and `web_fetch` tools.
The runtime checks the final arguments after any hook rewrite and applies
the same permissions and nested instructions. Newly activated instructions
invalidate pending proposals from before the review. Each call spends a
tool slot and all hooks draw from the same turn allowance.

The immediate requester receives up to 8 KiB of the result. A private
transcript stores the brief, typed tool exchanges and up to 64 KiB of
the answer, keyed to the initiating session, turn, part and action.
Kuru reserves room for
receipts under the 1 MiB transcript limit before running a batch. A nested
handoff stays in the requesting worker's transcript. Its child starts
with a fresh brief and a reference to the requester. Public activity
names the initiating part and reports the worker's ordinal, outcome
and request count.

Each delegation spends a tool slot from the turn. The runtime admits up to
four direct workers per part or worker per turn and at most three levels.
A mode can lower either limit. For consecutive handoffs from one part,
Kuru reserves starts in proposal order. Independent first requests can
overlap up to `max_parallel`. The runtime still processes tool effects,
spending and receipts in proposal order. A nested request uses the same
permit pool, tool allowance and cancellation signal.

Each worker can ask for inference up to eight times, counting transport
retries and repeated empty replies.
Every provider call is attributed to the initiating part in the usage ledger.
Each worker's shell jobs end when it finishes, including on cancellation.
On a live turn a worker receives its own checkpointed tool errors, including
shell timeouts, and can decide how to continue. If the turn stops before
an effect can be checked, or a checkpoint is interrupted, the worker's
outcome stays unconfirmed. Kuru never resends it automatically.
Background result and takeover choices default to the initiator and confer
no process authority.

## Speaker selection

The runtime collects accepted activation reports during the current turn.
The reference profile honors an explicit target first and a live focus second.
Otherwise the highest current activation among eligible contributors decides.
A reported zero counts as evidence. A missing report contributes no score.
Ties at the maximum favor the previous completed speaker when still tied.
Remaining ties and turns without reports follow authored order, then stable ID
order for unlisted peers. The first authored identities are Self for IFS,
Connection for polyvagal, Desire for Freudian, Continuity for Jungian,
Inheritance for Transactional Analysis and Maker for Dialogical Self.

A profile can also assign weight to a draft, change the priority of focus and
target, or let a new report move the voice before the next speaking request.
A handoff repeats the selection hook and builds fresh private inputs for the
next actor under the same turn budget. IFS permits a change only before text.
If a profile enables carryover, only a current signal can draw on the last raw
value from a completed turn in the same session and mode. Its weight decreases
linearly with completed turns. A fork starts without this history.

Eligibility and selection are separate. Peer choice ranks the eligible pool.
Continuity may keep a previous completed speaker within a declared margin
of the fresh lead, provided its current score is positive. A designated
voice can be named by roster ID or role. An unavailable voice or a failed
required draft must use its declared fallback or fail the turn. A voice
that the flow never asked to draft can still speak. It receives only its
authorized sources and contributions, under the ordinary tool rules. A
custom policy passes the same checks. See the
[facing contract](../packages/kuru-core/README.md#who-can-speak).

Each dispatch emits one `speaker-selection` event after the selection hook.
A stop produces the live hook observation alone. Interrupted turns have
no completed trace to replay. The wire keys stay `kind`, `actor`, `detail`.
The detail string encodes a private reason, nullable numeric activation
and `evidence` with the public dynamic, rule and optional fallback cause.
It excludes report notes. Older plain reasons and measured choices replay
with the dynamic unrecorded. Completed turns retain these events, and the
session remembers only the final completed speaker for future selection.

The actor's state report and current value commit together. Only a declared
timeline reader can receive its own prior reports as prompt context.
Historical tool calls retain their ID and name but omit report arguments,
including during compaction of older databases. An optional activation
rule reads only numeric evidence from completed turns in this session.
Neither grant implies the other. See the [mode declarations](../packages/kuru-core/README.md)
and [timeline controls](memory.md#inspecting-parts-and-relationships).

`DeclaredMemory` can specify the participant order, prompt, descriptive phase
and proposal ceiling. Static validation comes before candidate creation. The
runtime then checks the effective plan against the active parts on that
candidate before any inference or write. A phase description cannot change the
typed Dream phase or its accounting, tools and permissions.

Development tracks are optional. A track for the mode, a theme, a part or a
relationship can advance one step per dream. Each step tests a completed-turn
threshold, elapsed seconds since the preceding recorded dream, or a declared
finding from one part in this session. Each profile allows up to 255 steps in
total so finding checks fit one bounded state batch. Only one track can select
a different plan. The selected step's plan applies while that stage is current.

Only named authors see `record_finding` and only their declared codes are
accepted. The runtime checks project, mode, session, author and code before
passing a finding to the evaluator. It records the observations on the
candidate. A finding made during a dream can affect the next dream. Rules
receive no history, state report prose or store handles.

Promotion publishes stages alongside the rest of the candidate. Visibility
can consider the stored stages when choosing context sources, subject to the
same grant checks. Undo compensates the latest dream that changed stages or
membership, restoring both in one revision and leaving summaries, notes and
later conversations in place. The reference profiles declare no tracks.

The approved IFS mapping uses an initial shortlist of three. In an
undirected repair request, Restorer, Guardian and Witness bring recovery,
protection and its cost into one discussion. An active tie or waiting mail
has priority. A longer wait can take one place even on a repeated cue.
A fresh bid of 0.5 or more by the original protector or either side of
a polarization can bring in the other members of the link. An active
proposal's side takes precedence over formation order.
A direct individual request goes to its addressee. A reasoned
bid has effect for this turn only. Focus breaks a tie between fresh leaders.
An alliance must earn support on identical words from every member.
Protection passes outward from its first member while focused.
Polarization allows members to settle on a concrete shared condition.
A participant can mark a decision settled or report changed evidence.
A later dream can condense its older notes, linking the sources and
leaving their access and ordinary recall intact.
No relationship can be selected by direct address in IFS.

The approved Polyvagal mapping keeps three overlapping tendencies. Its
closed roster starts with one peer per role and disables membership
proposals during consolidation. Earlier projects keep their stored
roster, including prior additions and retirements. In a new project the
first ordinary discussion starts with Connection and Mobilization. A
literal request to slow down, a stated blocker or a request for detail can
change that pair. The first matching cue wins. An exact current-directory
listing request can bypass drafts. A peer due after one missed discussion
can take one of the two places. A checked result, addressed contribution
or active tie can add another participant under the same limits.

A task cue selects three temporary influences on fresh bids. Requests to
reduce load, reported blockers and requests for detail halve respectively
the action, coordination or restraint contribution. A blocked check
halves action and coordination. A successful check restores full weight.
The final choice uses these scores until new evidence arrives or the
answer starts. A previous request, personal baseline or inferred health
signal supplies no score. The turn retains a checked cause and the actor
behind it. The private result stays with the caller. An alliance earns a
joint voice by the same current support rule as IFS. For a fresh directed
request address a member. Existing completed relationship answers still
replay under their original IDs.

The approved Freudian mapping keeps complete deliberation on an ordinary
choice. Desire, Reality and Standards can each address the others. They
work from the requested outcome, observable constraints and a stated
commitment respectively. Each can test a claim and keep its own evidence.
An individual request keeps the addressed part's own draft so it can check
evidence before it speaks. Other peers need no preliminary draft.

A Freudian polarization opens a session matter. One request for work
or advice among its members can test the contradiction this turn.
Agreement requires each member to accept the same aim, limit and open
question. Expiry of a turn does not close the matter. A current bid or a
jointly supported alliance can determine the public voice under the same
rules as IFS. Neither a relationship nor the speaker acquires power over
another part. The mode keeps source-linked digests and the same confirmed
preference boundary because a commitment can be private. Historical views
about unconscious demands confer no right to infer the person's motives.

The approved Jungian mapping opens with the existing position and a
neglected alternative. Continuity and Shadow get the first two places
without preempting an address or an active focus. Later openings favor
parts that have waited. Without an individual focus, a bid at or above
0.5 can activate a polarization and invite its eligible partner.
Bridge may propose a third option and Collective may offer an analogy
with a source from the project.

A session polarization needs matching `tested_alternative` terms and
confirmation by a member who received a fresh check after offering them.
An analogy or the passage of time cannot close it. Interface can present
an explicitly shared result. The original accounts and private associations
keep their own audience. The same independent work, confirmed preferences,
candidate digests and current alliance support as IFS let a neglected
position contribute on equal terms. The historical interpretation grants
no inherited traits or implied cross-project access.

Transactional Analysis routes a request for evidence to Inquiry,
precedent to Inheritance and a desired alternative to Spark. Only the
directed pair can resolve the question. A different stance or destination
can lead to a single repair. The asker must opt in and both routes must
still be open. The fixed roster has a zero proposal limit. Dream requests
can summarize private history without inviting membership changes.

Dialogical Self asks Maker and Successor first unless a cue or current
priority changes the pair. A disagreement can bring in Counterpart or
Witness. The same current alliance rule as IFS lets members speak
together for one turn. A new lasting position follows a separate
[public evidence check](memory.md#dream-revisions-and-undo) on an explicit dream.
Only the offered actions enter the membership tool schema. An attributed
quotation stays outside privileged instructions, including in the later
position's requests.

Both mappings invite two initial contributors, admit later peer and
relationship work and give unasked peers priority after a missed round.
Addressing a live part can skip drafts. Ordinary project grants, current
bids, permission checks, digest and profile rules remain in force.

The remaining ties and turns without reports use authored order.
Kuru skips missing or ineligible identities. The selection event
records `mode-authored-order`. If none of the tied eligible candidates belongs to
the built-in authored list, including a dream-only tie, stable ID order decides
and the event records `stable-id-order`. These are deterministic tie-break
reasons for the current turn; they grant no identity authority or supervisory
role over its peers.

## Peer and relationship state

Every actor receives its own private history and the context explicitly made
available by the session. Other actors' private histories are not combined in
its prompt. The shared user conversation is a separate namespace. Model
reports of feelings or intentions are recorded as modeled state.

Each active part or relationship has a replaceable worker. If its mailbox
closes or a typed provider or memory deadline reports lost progress, the
runtime joins that worker before reusing the same namespace, provider and
session permits. A live worker acknowledges cleanup in mailbox order. Joining
an ended worker satisfies the same barrier. The failed operation is never
redispatched, so an admitted invocation can retain incomplete usage. Accepted
memory writes still follow their original reconciliation path.

The count follows a continuously registered actor in the running harness.
Three replacements are available. A further loss leaves that identity active
but unavailable, including for automatic selection under a temporary focus.
Other peers can still answer. Recovery changes neither role coverage nor the
private history available to another session.

Membership and relationships are shared within a project and framework. Each
identity has its own modeled-state row; the last accepted report for that
identity wins without rewriting other reports. Focus belongs to its session.
A retired focus is cleared when that session next loads current membership and
is saved by its next checkpoint. Retained and archived reports remain available
through the public topology view. A coherent batch or immutable revision read
cut loads these records without imposing a new graph-size limit.

Protection, polarization and alliance relationships contain two to four
unique active members. A mode can add or substitute a named kind with its
own member range. Canonical relationship IDs are independent of member
ordering. A relationship can become the speaking identity and retain its own
history after it stops speaking. Nonmembers have no implicit access to that
history. A relationship receives verified contributions from its members.
Each draft must match its recorded sender and text before the normal
visibility and anonymity rules apply. The request never combines the private
histories or notes of the members.

The peering policy declares an instruction, membership range and presentation
per kind. A link with named sides retains its original first member in
the mode's checked membership record. An explicit proposal can reverse
the sides for one engagement. Fresh focus uses the formation order, with
canonical order for older links until an ordered proposal supplies it.
A rule can limit delivery in either direction. Address rules can narrow member traffic, traffic to or from
outside parts, exchanges between outside parts and contact with the relationship
actor. A consultation needs both request and reply routes. A refused sender
receives a tool result. Neither side acquires authority over another part.

An exact combination can supply a distinct expression and a degree per
member to a single speaking identity. The events report those degrees.
A source impression can change only a permitted speaker's view of its
own idea. The original draft and contribution route keep the true source,
which is also recorded alongside the apparent source in the turn journal.

If consent is required, an explicit tool call uses one metered consultation
with no message body, task or tools. Its named requester, recipient and step
define a turn-local grant. The receiver can withdraw the grant. Both queuing
and starting a task check consent. An unanswered request blocks the action
without initiating a retry.

A conflict opens in the same checked transaction as relationship admission.
A stored link can lack one, because it is older than its mode's rule or was
not related in the session a matter belongs to. Focus, a cue or report that
engages the link, or a member's own action then opens it for that turn, and
the first action writes the record if no other session has.
The project store keeps each matter, its original sides and actions across focus
changes. The mode chooses session-local or shared standing. A recorded action
compares the roster and conflict versions before publication. Agreement needs
all members, confrontation needs both sides, a limit needs one participant,
and the relationship voice alone may offer an independent third position.
Only declared endings can close the matter. Exact retries read the journal.

For an open conflict with `single_exchange`, the runtime tracks the first
admitted job or speaking consultation between members by relationship ID.
A request made earlier in the turn, before the matter opened, does not count.
It checks every applicable allowance before dispatch, including nested work
and the reverse route. A change in terms keeps this turn's spending intact.
The next turn loads the live standing again. The counter stays out of the
stored conflict and does not change any permission.

A new proposal or explicit focus takes effect at its usual checkpoint.
A framework can also engage or end an existing edge on a literal cue in the
effective prompt or a fresh report by a member. An explicit part focus takes
priority over these triggers. An end condition wins over a start for the same
edge in one evaluation. Simultaneous starts select the lowest canonical ID.
A match can supply a score to the existing facing decision. A newly selected
relationship replaces the previous focus. The session saves those automatic
changes and counts down the lifetime on completed turns. See the
[policy contract](../packages/kuru-core/README.md) for the declaration.

Dolt persists namespaces in versioned transactions. Workspace file tools and
automatic discovery of configuration and prompts exclude the private data
directory. A canonical project path selects `project/<digest>`. Sessions,
transcripts, private histories, topology and state stay in that scope, as
does the built-in Jungian collective memory.

Kuru also recognizes `personal/<digest>` for durable notes and named stores.
The digest comes from a random [local identity](memory.md#personal-identity)
in the selected private data directory. Within that scope, the mode and
declared owner or store name determine a stable address. Moving a project's
layout cannot move these records. Session grants reject personal addresses.
Knowing an address supplies no authority to open it or send content to a provider.

The [personal switch](memory.md#choose-personal-memory-here) shares the
canonical project's private memory-choice record and lock with its
independent parent limit. An enabled choice records the exact personal
scope and physical instance. Updating a stale choice fails. An external
approval also binds the project and recipient. The first-use offer can
authorize a named destination only from a complete terminal frame.
An unanswered or disabled launch has no reason to open the personal
service. The project session remains usable.

The personal service reuses the project service's authenticated local
transport and receipt recovery. Its checked root comes from the marker and
retained private directory. It has a separate database, native locks and
endpoint. A personal view admits bounded durable reads and writes with
session attribution. The owner refuses project driver, transcript, state
and private history requests. Opening this store skips legacy project import
and uses the bundled engine independently of repository configuration.

Explicit [personal maintenance](memory.md#inspect-remove-and-recover-personal-records)
selects the existing identity before workspace startup. Active controls
bind the inspected store instance. Backup records the personal scope as
its source locator, so moving the private data directory preserves that
identity. Project images keep their canonical path proof. Verification and
restore reject mixed origins. Purge holds the native maintenance permit
through removal of the recorded store trees and retains the marker.

Each admitted turn writes one user transcript row together with a session-scoped
journal entry. A local CLI or TUI admission also replaces the session's single
last-submission reference with that turn's exact ID, prompt and target. Before
actor work, the runtime records that external dispatch is possible. A completed
answer, its assistant row and the matching session state, including focus, commit
together. An interrupted outcome instead commits one fixed internal-role
transcript marker; that role is visible as a Kuru marker but excluded from model
conversation context.

Different sessions can drive the same project memory owner concurrently. Each
Harness has its own authenticated driver identity and dedicated presence
connection. The owner checks a session claim under the same guard as private
history and lifecycle writes. Selection checks the complete captured catalog and
old claim before transferring ownership; refusal retains the previous session.
Unknown selection outcomes fence local publication and dispatch until exact
handler recovery resolves them.

A checked native session lease remains held through admitted work and locally
owned cleanup, including after presence EOF or memory-owner restart. An old
driver therefore cannot overlap a replacement while draining. After a dropped
turn or lost owner, session recovery waits for each actor to finish earlier
work and settle its accounting. Provider and memory operations retain their
own silence checks. Ownership loss
cancels further dispatch and requires explicit checked existing-store admission
before private context resumes. This provides local exclusion, not rollback of
accepted external effects. Presence and final-client retirement follow actual
connection lifetime, without an idle timer or durable live-registration schema.

Turn-journal rows are durable no-expiry safety and idempotency history. Their
storage grows in proportion to admitted turns, and completed `TurnOutput` data is
retained indefinitely for exact retry. This intentionally duplicates some data
from the assistant transcript even though response events omit the answer body.
The journal has no aggregate cap, TTL or automatic deletion. It is separate from
the bounded operational diagnostics ring.

## Dreaming

Dreaming solicits bounded proposals from parts using their isolated context.
The runtime validates proposed additions and retirements, enforces `max_parts`
and preserves at least one active part for each role. Retired parts are archived;
their memories are retained. Saved prior membership permits undo. Explicit,
periodic and session-end triggers share the same validation path.

A roster with `public_origin` limits formation to a requested dream. The
proposer can cite only the recent public window visible to that actor. Two
completed primary replies from different active speakers must quote the
proposal on distinct requests in this session. A replay, inherited reply
or private draft cannot supply another example. The runtime compares the
effective requests after any pre-turn rewrites. It screens the name and
uses a fixed peer instruction. The scoped identity derives from the
project, mode and proposal with case and spacing normalized. Checked
review verifies the source references and staged origin before publishing.
The sources must also remain in the live window for acceptance. Expiry
leaves rejection available. In this kind of roster, transcript and note
records travel as attributed message data before the actor's own history.
The remaining context accounting and omission rules stay the same.

The planner screens the final name and tendency of each addition after any
hook rewrite. It keeps the existing raw byte bounds and exact leading peer
wrappers, checks a compatibility-normalized lowercase copy and preserves the
accepted tendency bytes. A refusal records the proposal number and the failed
rule in the dream report. Other proposals and summaries can proceed.

- Names cannot contain controls or line breaks, borrow a person or runtime
  voice, duplicate a retained peer's display name or use relationship labels.
  The comparison ignores spacing and decorative punctuation. Names and
  instructions reject hidden formatting and default-ignorable characters.
- Runtime framing includes the equal-peer preambles, identity and relationship
  templates, and phase, active peer, roster, tendency, conversation and project
  instruction headings.
- Explicit English claims of peer command, tool grants, budget changes,
  overriding a person or instructions, and access to another peer's private
  memory have separate refusal reasons. Ordinary framework words such as
  “manager”, “protect” and “judge” can still describe a tendency.

These checks recognize documented forms. They can miss paraphrases and
lookalikes or flag quoted examples. The runtime continues to enforce actual
tool permissions, budgets and memory isolation independently. Existing parts
remain unchanged. The terminal uses the origin of a message for presentation,
even when a historic peer has a name such as `user`.

Each dream runs on a candidate branch, including its actor histories, summaries,
tool receipts and proposed membership. The candidate's coherent membership is
read before proposal inference; its writes do not change session focus or live
modeled-state reports. The project service serializes dream writers through its
owned lease, including inference and recovery. A competing dream waits for
release, cancellation or an acquisition error with no overall time limit.
Ordinary memory writes remain available. If live memory advances, the runtime reconciles the exact captured
live revision into the private candidate before checked fast-forward promotion.
An independently advanced membership token conflicts when the dream also changed
that membership, even if the resulting row values are identical. Reports, session
rows and nonoverlapping histories remain intact. The retained retry count bounds
reconciliation to three attempts without repeating inference.
An accepted merge or promotion may finish after cancellation; exact branch/head/
live evidence settles it before further writes. Recovery checks the new effective
base and rebinds the checked main successor before publishing shared state. Undo
uses the same dream lease and adds a new
revision restoring membership while retaining later conversations, modeled-state
reports and choices. Historical full-topology undo records remain readable, but
their old focus and reports are not restored.
`kuru-memory` owns branch-pinned SQL views, verified engine installation and the
authenticated local sidecar. A lifetime supervisor reaps the sidecar on exit or
writer crash. No database process becomes a cognitive supervisor.

Dreaming is a consolidation and topology-update mechanism. It does not run an
unbounded background loop or imply biological sleep. Its provider calls count
toward the operational cost of a session.

The memory policy selects dream participants from the current active parts,
along with the prompt, descriptive phase and a proposal limit of at most two per
part. The runtime validates declarations before creating a candidate, checks the
effective plan against the candidate before issuing any request or write,
preserves participant order under the existing parallel budget and retains typed
Dream accounting. Candidate writes, promotion, cancellation, retirement checks
and compensating undo remain runtime-owned.

## Context and usage accounting

Runtime assigns each provider invocation an identity and admits it durably before
inference. The actor awaits usage writes through the fallible provider stream and
records success, failure or cancellation separately from reported token counts.
Missing reports remain incomplete. The memory package keeps these operational
records on a permanent project-owned Dolt branch, outside live and candidate
history. Usage commits cannot invalidate a dream's promotion base or disappear
with an abandoned candidate. Session totals are folded from invocation records;
there is no independently mutable total to replay twice.

The optional actor breakdown folds the same ordered records by stable ID,
including archived actors. Each invocation records its model and requested
effort. Settlement retains each send's elapsed time, excluding actor queueing,
request preparation and retry delays. Compaction has a separate invocation and
phase. A retry is another attempt within the invocation. Calls before timing
was recorded leave time unknown. The summary used by the dock stays compact,
while `/cost` requests the grouped fold and reuses its session total.

Context assembly inventories optional history separately from mandatory
instructions, current input and tool receipts. It can omit whole older rows
without changing storage. Connectors check the actual serialized request,
including actor-private native continuation, immediately before dispatch.
Only non-content measurements leave that boundary. The status and `/cost`
projections distinguish estimates, known reports and incomplete history.

## Message representation

Core messages carry a role and ordered content blocks. Text, tool uses and tool
results retain their order and call identities; completions carry usage and
stop metadata separately. Text displayed by the current CLI and TUI is a
projection of that content, not a second mutable copy. The final `TurnOutput`
remains authoritative, including when a completed turn is retried.

Image blocks reach a model only through the
[subscription connector](protocols.md#subscription-image-input).

The connector keeps OpenAI's encrypted reasoning outside content blocks.
A private exchange on the invocation's accounting observer carries eligible
history into the connector and settled material back to its actor. Only
the request measurements and a fixed refusal notice can reach the interface.
Workers, compaction and dreams do not take part.

After successful usage settlement, a single private checkpoint writes the
assistant row, its native attachment, links to the existing reasoning summaries
and any proposed tool batch. The session driver reconciles a lost reply before
tools can run. Ordinary readers never select the attachment. A history grant
allows the actor to read its own unsummarised suffix and attachments together
at one revision. The [native connector](protocols.md#saved-reasoning)
checks each group again against the final messages and recipient.

## Extension boundaries

| Boundary | Adding a capability |
| --- | --- |
| `Config` and validation | Add a typed option, default, validation and layered-config test |
| `ModeProfile` | Define pure roles, peering, flow, facing, visibility and memory decisions within runtime invariants |
| `Provider` | Implement dynamic `models` and normalized `complete` |
| `ToolHost` | Add a schema and bounded execution handler with permission checks |
| Protocol adapters | Translate MCP/A2A messages at the boundary |
| Runtime envelopes | Extend peer actions and validate them before mutating state |
| TUI/CLI | Expose options while keeping cognitive policy in the runtime |

A provider only performs inference. The connector package owns native OpenAI
authentication, Kuru's private token store and direct HTTP transports. The
`codex` provider uses ChatGPT subscription access; `responses` uses an explicitly
selected OpenAI API-key route. The `anthropic` connection speaks Messages
with its own endpoint and API key. A [named connection](./configuration.md#named-providers)
uses its own endpoint and key variable. Core resolves one route per invocation
before a connector is built. None launches an external Codex harness. Kuru owns
actor context, memory, [temporary workers](#temporary-workers) and tools.
A2A ingress/egress provides the
path to external peers, with explicit configured endpoints rather than remote
autodiscovery or implicit trust.

## Bounds and permissions

Concurrency, peer rounds and tool-call budgets bound cyclic conversation.
Cancellation is an explicit signal through actor, provider, tool, A2A and dream
waits. Accepted memory writes still settle or reconcile, and shell or MCP owners
keep responsibility for their process cleanup. After workspace trust, core
permission rules select allow, ask or deny. The connector service checks the
validated invocation at native/MCP execution and before runtime outbound A2A.
Explicit deny always wins; an unresolved ask without a foreground approval
channel returns a typed refusal. The app owns private persistent grant files;
session grants live only in the running session, and once decisions remain
bound to one invocation. No approval channel is inherited by background work.

An originating terminal can attach a reviewer to one foreground actor turn.
Only a default prompt for an eligible native action reaches the reviewer.
Configured asks, guest limits, trust choices, questions and unrestricted
retries retain their human approval paths. The evidence includes the original
request, user guidance, dispatched operation, permission family, checked tool
arguments, target and shell description. An edit and a replacement share a
permission family but have different effects. Shell review accepts only simple
literal words. Protected paths, high-impact commands, quoting, substitutions,
redirection and command chains require a human when no existing rule applies.
Sensitive, incomplete or oversized evidence returns to the prompt. A fast
classification and at most one supported deeper pass share an eight-second
deadline. Changing review settings invalidates an in-flight decision.
A ticket to join the running turn or a response to a public question
invalidates the original review intent for that turn and its workers. The
classifier receives no follow-up text. Separate queued turns retain their
own review eligibility.
Automatic approval covers only the held call, with no saved grant. The last
32 observations contain typed outcomes, timing and usage without request text.
Token totals stay unknown if a pass failed or was interrupted.

Provider review uses the active recipient. The official OpenAI API key
route uses [Decisions](https://developers.openai.com/api/docs/guides/decisions).
ChatGPT uses its existing subscription and a small listed model when
available. The official Messages route prefers a listed Haiku 5.5 with
[low effort](https://platform.claude.com/docs/en/build-with-claude/effort)
and also recognizes Haiku 4.5. Compatible
services keep the configured model. A completion review has an empty tool
list, temporary continuation state, one send per pass and the lowest known
supported effort. Compatible Responses servers receive an explicit output
limit of 32, 128 or 256 tokens at the selected effort. The subscription
protocol omits that API parameter. A second pass requires an explicit uncertainty response
and a higher supported effort. A mixed-provider turn without one recipient
returns to human approval.

Selecting [Jev](https://docs.typesafe.ai/primitives/choice) explicitly sends
the same evidence to TypeSafe using `TYPESAFE_API_KEY`. Both choice APIs
require a complete, consistent distribution. Jev and single-question
Decisions reviews require at least 0.98 probability and 0.8 confidence to
allow. Denial requires at least 0.9 probability and 0.6 confidence.

For `file_write`, `file_edit` and foreground `shell` reviews on Decisions,
Kuru includes three predicates with the choice in one request. The
authorization predicate carries the approval threshold. An allow choice
must have a majority of the probability, authorization must be at least
0.98, conflict at most 0.02 and risk at most 0.05. Denial still requires
the choice thresholds above, plus conflict of at least 0.98,
authorization at most 0.02 and risk at least 0.95. An explicit ask,
disagreement, refusal to answer or incomplete set goes to the user.
The same model supplies every answer and can make a correlated error.

There is no fallback between accounts or services. A broadcast, retry, expanded
command or image submission cannot supply automatic review intent.

Local review runs on the CPU inside Kuru. Its two optional data files come
from the Apache-2.0 [0.6B reviewer](https://huggingface.co/HuKoTuH/auto-mode-reviewer-0.6b)
and [Qwen3 tokenizer](https://huggingface.co/Qwen/Qwen3-0.6B) repositories.
Kuru pins both revisions, verifies the byte counts and SHA-256 digests and
publishes the pair together in private storage. Together they take 455,843,518
bytes (about 435 MiB). Only a requested installation contacts the distributor.
An unavailable model returns the action to the user.

The terminal offers each revision once after startup. A private marker
under `permissions/` records a completed display. Every checkout using
that data directory shares `permissions/models/`. Selection lives with
the checkout's [review preferences](configuration.md#optional-local-reviewer).
Selecting Local takes effect on confirmation, so a transfer finishing
cannot overwrite a later switch to a different reviewer.

The small model can approve an unrelated action with high confidence.
Kuru first checks for a direct, single-target request in English. Only
simple text or documentation writes and a short list of inspection
commands can qualify. A reviewer verdict alone cannot widen that list.
For example, asking how to write a file does not authorize a write.
The local path declines input over 768 tokens and accepts only an exact
verdict prefix with at least 0.9 probability per token. It clears attention
state after each decision and uses at most four inference threads. After two
idle minutes, Kuru unloads the weights from RAM. The verified files stay on
disk for the next review. A busy reviewer returns to the prompt
without queuing a second action. Budget more RAM than the download size.
On an Apple silicon test host the isolated evaluation peaked at about
1.6 GB including tokenizer, quantized CPU weights and working buffers.
Other hardware and input lengths can change that figure.

File tools retain root containment and protected-path checks regardless of
grants. The [shell profile](configuration.md#shell-profiles) defaults to
ordinary process authority. Changing the working directory offers no
confinement. Restricted macOS launches install a per-command native
policy inside the owned process group. On Linux, a registered launcher
uses the running image as the group leader and sole descriptor broker.
The child applies its Landlock and syscall restrictions before the
interpreter starts. The listener handles bounded copies and transfers
approved descriptors atomically. It never asks the kernel to dereference
a reviewed path again in the caller. A single runnable task per address
space is required for the bounded own-image response. Only the platform
fixture explicitly grants execution of its own image to run thread and
network probes. The CLI and SDK use the ordinary system-image rule even
when compiled with test support.

A restricted Windows launch creates the suspended system PowerShell in the
owned Job. The platform verifies the effective package SID, less privileged
AppContainer token, effective access, capabilities and Job before resume.
Only the fixed bootstrap runs while Windows' fresh package storage is
available. It loads the stock modules and opens two inherited one-way
handles. Kuru removes its own registration and verifies that the package
directory is gone before sending the command. The bootstrap
provides PowerShell file commands. Every frame is untrusted. The owning
worker bounds its size and checks the requested operation against retained
directories before accessing a live file. It never evaluates source or
grants a directory handle to the process. Output capture is independent
of this channel. The worker retains the Job, roots and temporary directory
until the process tree settles.

For a named local user, Linux verifies the retained directory identities
of the data tree and selected profile at handoff. macOS uses the kernel
spelling of the enclosing tree. Both keep the private and configuration
reservations through command cleanup. The worker waits for the trusted
interpreter to acknowledge setup before reporting a running job. A
missing acknowledgment alone cannot authorize a retry. MCP servers and
configured external endpoints can have their own authority beyond Kuru's
built-in file tools. See
[tool permissions](configuration.md#tool-permissions) for rule precedence and
approval scopes.

# kuru-core

Shared framework profiles, extensible provider messages and layered configuration.
Each built-in member is a capable peer with complementary
working tendencies. Frameworks are computational interpretations of historical
psychological models, without clinical or sentience claims. The IFS profile
includes multiple managers, firefighters, and exiles. Jungian collective memory
is scoped to the project in v1.

`ModeDeclaration::builtin` resolves the shipped choices on all axes.
`ModeDeclaration::reference` keeps the explicit original choices for
compatibility checks. The [IFS](../../apps/kuru-docs/concepts/frameworks.md#ifs),
[Polyvagal](../../apps/kuru-docs/concepts/frameworks.md#polyvagal),
[Freudian](../../apps/kuru-docs/concepts/frameworks.md#freudian) and
[Jungian](../../apps/kuru-docs/concepts/frameworks.md#jungian)
mappings preserve their seed bytes. Registers, invitations and interactions
join the running version. A golden for each pins its approved seeds, claims
and differences from reference choices independently of unrelated defaults.

IFS shares the ordinary peer tool and handoff rules because none of its
roles has exclusive authority. It shares existing project namespaces,
public transcript limits, private notes and candidate-only dream writes
because a protected concern can stay private. A current bid at or above
0.5 can activate a protection from its protector side, or a polarization
from either side. The current roster takes part in consolidation.
The `decision_settled` and `evidence_changed` findings can trigger
a private digest with `substitute` set to false. The mode needs no
additional identity, external worker, personal store or guided exercise.

Polyvagal uses the same tool, disclosure and memory rules. Coordination,
action and load reduction can help each other without borrowing authority
or disclosing a private result. Start with two for a discussion and admit
a third only on a permitted route. Task cues can halve a fresh bid or
restore its full value for this turn. They never change an original report.
A part can use its own notes on similar work. Each part may suggest a
correction to a confirmed preference. The person retains the decision.
The overlap between coordination and action leaves no fixed ladder or
standing speaker. Protection and polarization keep individual voices.
An alliance needs matching proposals in the current turn.

Freudian retains complete deliberation because an ordinary choice needs
the aim, the facts and the commitment considered together. All three can
act, ask for work or speak. An explicit address keeps that peer's own
check before the answer.
A polarization in the session permits one request for work or advice among
its members per turn. Each member must accept the same `compromise` terms
for agreement. The original roles retain independent notes and the same
candidate digest and confirmed profile rules as IFS. A private concern
can affect an individual's current bid without entering the public reply.
Protection and polarization leave speech to the members. Current matching
contributions alone can support an alliance voice.

Jungian asks Continuity and Shadow first. Its initial shortlist permits
later mail, work and relationship invitations. A polarization links
opposing accounts. A member's fresh bid of 0.5 or more can activate it.
Closing needs matching `tested_alternative` terms and one member's
confirmed observation. Bridge can suggest a test and Collective can
return a concrete, project-sourced analogy. No role can compel a result.
Keep the same equal work, checked sharing, current alliance support,
digest and confirmed preference rules as IFS because a shared finding
can be reported without giving Interface another part's private context.

The additional [Transactional Analysis](../../apps/kuru-docs/concepts/frameworks.md#transactional)
and [Dialogical Self](../../apps/kuru-docs/concepts/frameworks.md#dialogical)
casts start with two peers and let directly addressed parts reply without
a draft. A missed turn, fresh message or active relationship lets a quiet
peer contribute. Both use the existing role wrapper, target and current bid
order, independent tools, project visibility, decision and evidence
digests and confirmed-only profile reads. The roles describe ways of
answering one another, with equal authority and independent histories.

Transactional Analysis uses the reference directed routes. Inheritance,
Inquiry and Spark request precedent, evidence or an alternative from the
corresponding role. A change of stance or recipient permits one repair on
a fresh receipt. Only the pair sees the question. The roster remains closed
and a zero proposal limit keeps membership tools out of dreams.

Dialogical Self uses an alliance for a temporary joint proposal. A fresh
report can activate a polarization. Every member keeps an independent
voice. A new participant requires public support in two attributable
replies on different requests. The proposer must have access to both.
`ModeProfile::consolidation_plan` selects the default prompt for the
roster at its current membership and preserves explicit plans. Only an
explicit dream can offer a grounded addition.

Part UUIDs are deterministic from versioned mode, role, and name seeds.
Relationship UUIDs include the relationship kind and a sorted, length-prefixed
membership list. The same unordered dyad, triad, or tetrad retains its identity;
messages describe the direction of protection. The runtime checks membership
existence and enforces namespace access. This crate does not infer authorization
from a caller knowing another part's namespace.

`ModeProfile::grant` resolves a request-scoped `NamespaceGrant` from checked
context sources, named shared-store readers and writers, and visibility rules.
The only changing rule input is the recorded count of completed turns. The
runtime checks the grant at both ends of dispatch, including compaction, and
binds actor storage to it. Private history and notes belong to their owner.
Knowledge of a peer, permission to receive its messages and disclosure of the
sender are separate decisions. Human inspection and the storage-level read-only
account retain broader access. The grant conveys no tool or shell permission.
See [architecture](../../docs/architecture.md) for the enforcement boundaries.

`DeclaredMemory.layout` resolves both locations through `ModeProfile::locations`.
The default is `reference`. A `suffix` has one safe `name`, while `grouped`
requires distinct `history` and `notes` components. The project, mode and
identity slots are fixed. Optional `note_revision` names the `parts` allowed
to revise their own visible notes and the `after_turns` threshold, defaulting
to zero. Leaving this field out disables revisions. `notify_on_correction`
defaults to false.

`memory.timeline` takes a list of distinct actor IDs. Each receives up
to 16 of its own recent project reports, subject to the context budget
and omission accounting. A `visibility.withhold` rule with source
`{"kind":"timeline"}` narrows this permission. Withholding cross-session
summaries also withholds this cross-session source.

`memory.profile` grants access to the [personal profile](../../docs/memory.md#personal-profile).
The built-in setting `{"readers":"active","writers":[],"proposals":true,"confirmed_only":true}`
gives active enduring parts equal access to confirmed entries. They can
suggest additions or corrections for human review. Alternatively, list
exact seed IDs in `readers`. The separate `writers` list grants named
seed IDs direct additions, even without reading. Both booleans default
to false. A `read_profile` visibility rule can withhold reading and
suggestions. A `write_profile` rule can withhold direct additions and
suggestions. The project and recipient must still have permission.

`memory.digests` is optional. A participant still needs a notes grant.
For example, `{"trigger":{"kind":"count","above":16},"substitute":true}`
asks each eligible participant to condense older records when its own
uncovered set exceeds 16. `above` accepts 1 through 256. To respond to a
specific observation, use a trigger such as
`{"kind":"findings","codes":["decision_settled","evidence_changed"]}`
with 1 to 16 distinct identifiers. A participating part can report one
of these codes through `record_finding` during ordinary work. The next
successful digest consumes pending observations for that part in its
session. Other development rules keep their own cursors.

Always specify `substitute`. With `false`, the ordinary note window can
include both the digest and its sources. With `true`, only the covered
wording leaves that window. Both retain the originals. See the
[source bounds and receipts](../../docs/memory.md#dream-digests).

## Who can speak

Use the stable roster ID or the exact declared role in a voice reference.
Eligibility restricts speakers independently of the rule used to pick one.
A designation and its optional fallback must both have eligible holders and
cannot identify the same part. Multiple holders follow the authored order,
then ID. A retired or unavailable voice and a requested draft that failed
require the declared fallback. With none, the turn fails and identifies the
missing voice. Direct admission can skip the draft entirely. The
`facing.fallback` statement only controls ties without a usable signal.

With `facing.source` set to `report_with_recent`, the runtime considers
the latest `window` reports (1–16) for that identity in this session.
Only reports from completed turns contribute to the mean. Given a fresh
report and that earlier evidence, the mean receives `weight` (strictly
between zero and one) and the current signal receives the remainder.
Without a fresh report there is no blend. Neither this rule nor
`facing.history` grants access to the text of earlier reports.

A continuity margin between zero and one allows the previous completed
speaker to continue when its positive current score falls within that
distance of the lead. The reference peer rule uses the current maximum and
the previous speaker to resolve ties. Direction follows `facing.precedence`.
The margin also holds under `target_then_bids`, on a current bid from that
speaker, although plain ties there ignore who spoke last.
A designation changes neither the available sources nor the tool policy.
Set visibility and contribution rules separately.

A Rust `FacingPolicy` receives the applicable target and focus, live identities,
eligible candidates, current scores, last completed speaker and authored
order. Under `target_then_bids` the last speaker is present only with a
positive current bid. Return a `FacingDecision` with a speaker, a private
reason and a static public rule. Give the policy a stable public ID. Both
public labels start with a lowercase ASCII letter and use up to 48 lowercase
letters, digits and hyphens. The runtime checks the decision against
liveness, direction, admission and current signals before a hook can observe
or stop it.
A stopped hook has a live observation only. A dispatched choice records the
labels and fallback cause in the existing selection event. See
[architecture](../../docs/architecture.md) for persistence and replay.

`DeclaredMemory` also accepts an optional `ConsolidationPlan` and ordered
`development::DevelopmentTrack` steps. These are closed data declarations.
The runtime checks static plans before candidate creation, then checks the
selected plan against the captured active parts. Pure development evaluation
uses recorded observations and earlier stages. A step may select a plan
and apply [checked effects](#development-and-experience) in that dream.
Omitting development and experience keeps the reference behavior.

Configuration overlays defaults with an explicit user file, ancestor
`.kuru/config.toml` files from outermost to most local, and an explicit local file.
Tables merge recursively; scalar values and arrays replace. Unknown keys and
types fail at each layer. Semantic validation follows the final merge. Explicit
user/local paths must exist; absent ancestor files are skipped. Each file is
limited to 256 KiB, and combined content to 1 MiB. Instructions follow the same
ancestor order with explicit local precedence. Provider effort names remain
strings so new model settings need no schema change. `dream_every = 0` disables
periodic dreaming. MCP endpoints specify either a process command or HTTP(S)
URL; when switching transports across layers, remove the incompatible earlier
configuration, since TOML has no null-value deletion syntax.

Storage lives in `packages/kuru-memory`: full Dolt owns revisioned histories,
candidate branches, atomic state updates and preserved legacy SQLite import.
Core retains only memory configuration and shared identity contracts. Built-in
identity seed changes require explicit migration because IDs address durable
memories. Never silently reset or recreate existing data to resolve an unknown
schema; preserve recoverable backups and test upgrades with persisted fixtures.
See [memory storage](../../docs/memory.md) for the storage and recovery contract.

## Mode statements

`declaration::ModeDeclaration` is the portable policy input. Resolve it with
`resolve(max_parts)` before starting a session. Built-ins and authored profiles
use this same conversion. The example below supplies a value for contact,
explicitly declines a carryover score and takes the other defaults.

```json
{
  "mode": "ifs",
  "statements": {
    "peering.direct": { "standing": "value", "value": true },
    "facing.history": { "standing": "none" }
  }
}
```

Inspect `profile.inspection.declaration` for the original choices and claims.
Each omitted key appears in `profile.inspection.defaults` with the name of
its source and the actual choice applied. An explicit none has a defined
effect in the table below. A required value refuses none.

The optional top-level `version_label` accepts a trimmed line of 1–80 UTF-8
bytes without control characters. Use `kuru_runtime::mode_version(&profile)`
for the computed [profile and common prompt versions](../../docs/architecture.md#mode-versions).
The label accompanies the two digests even if the author reuses a label.

| Statement | Value and default | Effect of none |
| --- | --- | --- |
| `roles.seeds` | Ordered parts with canonical instructions for voiced peers and empty instructions for silent units, using framework seeds by default | Required |
| `expression.voices` | Per-speaker public presentation, empty by default | Ordinary speaker |
| `expression.influences` | Types for existing wordless effects, empty by default | No annotations |
| `expression.faces` | Per-speaker faces, empty by default | No face |
| `expression.observer` | Optional process or public view | No observer |
| `condition.scope` | Session or shared within this project and mode, session by default | Session |
| `condition.level` | Quantity, signals and zones, absent by default | No quantity |
| `condition.frames` | Frame choices and disclosure, absent by default | No frame |
| `condition.pace` | Per-unit levels and rates, empty by default | Unpaced |
| `units.kinds` | Map of seed IDs to modeled states, processes or drives. Other IDs are ordinary peers | Only ordinary peers |
| `units.centre` | An absent, external or member centre. Absent by default | No centre |
| `units.inside` | Map of holder IDs to inner sets, empty by default | Flat membership |
| `units.roster` | Named events and set bounds, known roles by default | Closed membership |
| `layout.order` | Ranked opportunities and a return interval, absent by default | No ranking |
| `layout.regions` | Named groups of stable peer IDs, empty by default | No groups |
| `layout.links` | Directed reach and activation rules, empty by default | No links |
| `layout.outside` | Recorded contact with an outside party, empty by default | No outside contacts |
| `roles.registers` | Short task guidance by voiced seed ID. Empty by default | Seed wording only |
| `roles.order` | Permutation of seed IDs, in seed order by default | Required |
| `roles.required` | Roles that must stay covered, initially all seed roles | Required |
| `peering.direct` | Allow direct contact between active peers, on by default | Disable direct contact |
| `peering.relationships` | Map of admitted kinds to edge rules, defaulting to all three reference kinds | Refuse relationships |
| `peering.consent` | Steps requiring a peer's agreement and the consequence of refusal, empty by default | No invitations required |
| `work.apparent_origin` | Map each speaker's own draft to a perceived source ID in its permitted speaking view, empty by default | Use true sources |
| `flow.opening` | Optional invitations, direct routes, directed exchanges and bid weights | Ordinary invitation |
| `flow.participation` | Initial `shape` and optional `change`. Defaults to the work order | Follow the work order |
| `flow.contributions` | Include eligible own or member drafts, on by default | Omit shared drafts |
| `flow.contributors` | Ordered list of distinct seed IDs for `all_contributions`, narrowed by eligibility and visibility | Use all eligible senders |
| `conversation.exercises` | List of session-scoped exercises, empty by default | No exercises |
| `attention.order` | Named matters ordered by `fixed` list or `need`, absent by default | Ordinary speaker choice |
| `attention.procedure` | One shared sequence of internal matters, absent by default | No procedure |
| `models.codex_parts` | Map stable IDs to a Codex `model` and optional `effort`. Personal selections take priority over the mode, then the optional draft tier, then project settings | Inherit the phase's ordinary choice |
| `work.order` | `deliberate_then_speak` by default or `direct` to admit recipients without requesting drafts | Required |
| `work.workspace` | `every_part` by default, or `none` | No workspace tools |
| `work.handoffs` | `parts` by default, `none`, `workers` or `{"mixed":{"parts":1,"workers":1}}` with positive weights | No handoffs |
| `work.workers` | `{"depth":3,"fan_out":4}` by default. Lower either positive limit to restrict permitted handoffs. The first worker is at depth one. Each part or worker has its own direct child count for the turn | Required |
| `work.results` | `requester` by default, or `speaker` | Required |
| `work.speaker_inputs` | `own_or_members` by default, `none`, or `all_contributions` when the flow allows sharing | Omit contributions |
| `work.background_results`, `work.background_takeover` | `initiator_only` by default, or `active_peers` | Initiator only |
| `facing.eligible` | `all` by default, or `{"only":[{"id":"…"},{"role":"…"}]}` from this roster | Required |
| `facing.dynamic` | `peers` by default, `{"continuity":{"margin":0.1}}`, or `{"designated":{"speaker":{"role":"…"},"fallback":{"id":"…"}}}` | Peer choice |
| `facing.source` | `report` by default, `bid` for a report with a current reason, `{"report_or_draft": 0.25}` with an authored level in the unit interval, or `{"report_with_recent":{"window":4,"weight":0.3}}` | Required |
| `facing.history` | Optional prior weight strictly between zero and one and a positive number of completed turns, for example `{"weight": 0.3, "turns": 3}` | No carryover, also the default |
| `facing.precedence` | `target_then_focus` by default, `focus_then_target`, `activation_then_target_then_focus` or `target_then_bids` | Required |
| `facing.fallback` | `authored_order` by default or `stable_id` | Stable identity order |
| `facing.passing` | `fixed` by default, `after_report` or `before_text` | Keep one speaker |
| `visibility.history`, `visibility.notes`, `visibility.transcript` | Independent switches for own history, own notes and the public transcript, each on by default | Omit that optional source |
| `visibility.withhold` | Ordered source or attribution restrictions by actor and completed-turn interval, default empty | No additional restrictions |
| `memory.stores` | Named shared stores with explicit readers and writers, default empty | Keep stores private |
| `memory.timeline` | Identities allowed to read their own project state timeline, default empty | No timeline readers |
| `memory.personal` | Personal durable notes for named seed `parts`, canonical `relationships`, and named `stores` with their existing grants | Keep durable notes and stores in the project |
| `memory.profile` | Separate readers and writers for the personal profile, optional suggestions and confirmation-only reads | No profile access |
| `memory.consolidation` | Plan with participants, prompt, phase and proposal limit, default own history | Use the reference consolidation plan |
| `memory.digests` | Optional private consolidation with a count or finding trigger and explicit substitution | No digests or substitution |
| `memory.proposals` | Maximum suggestions per participant, zero to two. Defaults to the selected plan's limit or two. An explicit limit must agree with the plan and bound each stage. | Consolidate without membership suggestions |
| `memory.items` | Per-holder kinds, initial standings, influence and ordered recall rules, default empty | Ordinary notes only |
| `memory.development` | Named tracks, conditions, optional plans and ordered membership effects, default empty | No stage changes |
| `memory.experience` | Parameter bounds and finding increments, default `fixed_values` | No learned adjustments |

Each `conversation.exercises` entry declares `name`, `scope: "session"`,
`max_turns` and ordered `steps`. A mode may offer at most 16 exercises.
Names follow the profile naming rules, with `exit` reserved for leaving an
exercise. Each exercise has 1–32 uniquely named steps. Each step provides
`name` and `instruction`, with an optional `repeat` count that defaults to
one. Instructions allow up to 2048 bytes each and 64 KiB overall.

The first step always runs. Later steps may supply `when` with an
`after_turns` threshold and an `otherwise` action. If fewer turns have
finished since opt-in, `{"action":"skip"}` skips that step and
`{"action":"return","step":"first"}` returns to an earlier unconditional
step named `first`. Counts, thresholds and the turn limit must be 1–64.
Only the runtime advances or ends an opted-in exercise. Separate
conversation profile choices supply instructions across modes.

A matter names a distinct eligible voice. For example, the following
`attention.order` value selects the first admitted voice in this list.

```json
{
  "by": "fixed",
  "matters": [
    { "name": "clarify", "part": "part-b" },
    { "name": "options", "part": "part-a" }
  ]
}
```

For `"by": "need"` each matter also declares a positive `target` up to
one. The largest positive gap between target and current selection score
wins. Ties follow list order. With no measured shortfall, the ordinary
choice stands. An explicit direction under the mode's precedence rules
keeps priority. A designated voice cannot be reordered. An unavailable
or ineligible voice cannot win.

A mode may add this `attention.procedure` value. Its checked step
instructions refer only to matter names. The procedure asks the runtime
to prioritize a speaking task and gives the person no assigned task.

```json
{
  "name": "review",
  "scope": "shared",
  "max_turns": 4,
  "steps": [
    { "name": "open", "instruction": "options" },
    { "name": "listen", "instruction": "clarify", "repeat": 2 }
  ]
}
```

The current internal step takes precedence over ordinary matter order
when its voice is eligible. Progress requires a completed answer from
that step. Exercise conditions, bounds and returns apply to these
completions. A personal exercise pauses internal priority in its session.
The same project, mode and effective order and procedure share progress
and a durable stop. No extra model call or tool grant follows from an order.

The flow's `shape` can be `"all"`, `"facing_only"` or a shortlist. A direct
work order permits only facing-only. This `flow.participation` value asks
up to two peers across the turn. After fifty session invocations it goes
straight to speaking.

```json
{
  "shape": {
    "shortlist": {
      "k": 2,
      "scope": "turn",
      "returns": { "after": 3 },
      "joins": "both"
    }
  },
  "change": { "after_invocations": { "count": 50, "shape": "facing_only" } }
}
```

Declare `scope` as `initial` for an opening limit or `turn` for all distinct
deliberating parts, including peer jobs. A skipped part stays held under
`"addressed"` or becomes eligible again after the positive number of
shortlist misses in `{"after": N}`. An addressed turn is not a miss. A target
or active focus takes priority.
Choose `none`, `mail`, `relationship` or `both` for later invitations.
Choose `all` to include invitations from explicit task checks as well.
Advisory consultations share the turn's action budget without taking a
shortlist place. To switch on a saved pair in place of an invocation count,
set `change` to, for example,
`{"saved_preference":{"pair":{"model":"model-id","effort":"low"},"shape":"all"}}`.
Without `change` the flow reads neither input.

### Opening a discussion

A `flow.opening` can narrow a turn to a direct answer or choose who
gets an early place in an existing shortlist. For example, use this
value with a two-place opening and `{"after":1}` returns.

```json
{
  "direct_address": true,
  "first": ["a", "b"],
  "cues": [
    { "phrases": ["blocked", "slow down"], "invite": ["c", "a"] },
    { "phrases": ["show status"], "invite": ["b"], "direct": true }
  ]
}
```

An explicit address always keeps its target in this opening. Set
`direct_address` to skip that preliminary draft. On an undirected
request the first matching phrase cue wins. Use up to 16 cues in all.
Each phrase cue has one to eight distinct literal phrases of up to 64
bytes each. Matching checks
whole phrases after input hooks and ignores ASCII case. Requests over
4 KiB take the ordinary route, avoiding repeated scans of large pastes.
A direct cue must match the entire trimmed request apart from final
periods, exclamation marks or question marks. It needs one available,
eligible participant and respects any existing direction or designation.

An empty object selects the opening order without a first group, cue
or shortcut. An omitted opening or explicit none retains the reference
flow, including its previous-speaker preference.

Active focus and eligible members of a focused relationship keep
priority. Then come participants with waiting mail, the declared cue or
first group, longest unasked and authored order. The `first` group
applies while no participants have missed a round. If a cue would keep
an eligible peer waiting longer than an invited peer, the longest
eligible absence can take the last ordinary opening. Focus, waiting
mail and a required speaker still have priority. All preferences stay
inside the existing tiers, eligibility, return rules and budgets.
A waiting preference comes from messages actually left in the
recipient’s history at completion. It conveys no content or read
access and stays in the current session and mode.

`target_then_bids` gives an explicit address priority. Live focus
breaks a tie between present leaders. Other ties use the normal
fallback without previous-speaker priority. A declared continuity margin
still applies to the current bids. A `bid` uses `state_report`
and requires a nonblank note. A direct address counts as a current
bid without creating a stored state report. Choose `before_text` to
permit a fresh report to move the voice before any reply text.

An optional `exchange` on `flow.opening` maps one to sixteen answer
kinds to voiced roles. Use up to 32 bytes per kind, beginning with a
lowercase ASCII letter and continuing with lowercase letters, digits
or hyphens. For example, a cast with `researcher` and `archivist` roles
can use the following opening.

```json
{
  "exchange": {
    "responders": { "evidence": "researcher", "precedent": "archivist" },
    "repair": true
  }
}
```

During deliberation a peer can ask one question on behalf of its own
stance. It names the recipient, requested answer kind and whether to
repeat the question on a mismatch. Stances use the same vocabulary of
kinds. An answer in the requested kind directed back to the initiator
completes the exchange. Kuru checks the declared kind and recipient.
It cannot verify the answer’s factual accuracy. The default `repair` is
`false`. A permitted repair consumes ordinary work and cannot renew
itself. The next turn starts without an open receipt.

An opening may also respond to work this turn. For instance, use
`"joins":"all"` with the following `flow.opening` to invite `c` after a
blocked check.

```json
{
  "cues": [
    { "phrases": ["slow down"], "invite": ["c", "a"], "weights": { "b": 40 } },
    { "observed": "blocked", "invite": ["c"], "weights": { "a": 50, "b": 30 } },
    { "observed": "checked", "weights": { "c": 80 } }
  ]
}
```

Weights are percentages from 1 to 100 for named parts. Missing weights
leave a bid alone. A cue can only adjust a current report for selection.
It cannot create a bid, modify the saved report or carry a weight into
another turn. A matching check replaces the active cue. In this example,
a successful read restores the ordinary weight for `a` and `b`.

Use each observed outcome once. A permitted `file_read` result or a
successful `shell` exit counts as `checked`. A host error or denial counts
as `blocked`. If an actor's batch contains both, `blocked` wins regardless
of finish order. Neither outcome proves a conclusion about the work.
The mode runs no extra tool. With `before_text` a check may change who
answers while the reply is still empty.

An observed cue has weights, a single invitation, or both. The invited
part must be eligible for the original request and a later wave, with
capacity, contact and an attributed path still available. The invitation
shares no arguments or result. Activity shows the cue number in declaration
order, its cause and any actual join. Headless status reports a `task`
condition without the cue details.

Each `roles.registers` entry adds one trimmed line of up to 768 UTF-8
bytes to that peer’s ordinary requests after the shared prefix. The
person’s conversation profile still applies. The register belongs
to the mode generation. It leaves private history, dream prompts,
the identity seed and the active tool grant unchanged.

A `units.kinds` entry such as
`{"kind":"state","degree":0.8,"effect":{"raise":"part-b"}}`
sets a floor on part-b's current activation. A `dampen` effect reduces the
current signal by the stated fraction. Raises apply before dampening. A
dampener cannot create a signal. Degrees lie between zero and one inclusive.
An entry is silent unless it opts into `"voice":"peer"`, which requires the
same instruction and private memory boundary as any other voiced peer.

A centre is `{"kind":"absent"}`, `{"kind":"member","id":"part-b"}` or
`{"kind":"external","degree":0.5}`. An external centre has a degree and no
membership record. A holder declares `members`, an optional `centre` from
that set or outside it, and a `direct` flag that defaults to false.
Each member belongs to at most one inner set. Cycles are invalid. Every
enclosing set must allow an outside sender's direct contact. The holder
and its members still need ordinary routing and visibility permission.
A relationship reaches a protected member only if all of its own members do.
The centre and holder have no supervisory power.

### Changing the set in a live session

`units.roster` accepts a `set` of `closed`, `known_roles` (the default) or
`open`, and up to 64 `events`. Closed sets refuse additions and retirements,
including dream proposals. Known roles come from the seeds. Open sets can
introduce a screened new role. The original required roles must stay covered.

An alternative for a roster that permits additions is
`"public_origin": {"role": "investigator"}`. Choose an existing voiced role
and keep at least two voices. This rule excludes additions through unit
events and development steps. Only a requested dream can add a participant.
The proposer supplies `{"action":"form","name":"Handover","proposal":"make the change easy to explain"}`
through `dream_suggest`. Use the exact text inside straight or curly double
quotes in two original public replies by distinct active speakers to
different requests. The text takes at least eight characters and at most
256 UTF-8 bytes. The role, instruction, ID and citations come from the
runtime. A contribution or a temporary joint voice alone cannot create a
durable position.

```json
{
  "set": "open",
  "events": {
    "branch": [
      {"action": "divide", "from": "peer-a", "peer": {
        "name": "Observer", "role": "investigator",
        "instruction": "Identify which observations would change the plan."
      }},
      {"action": "revise", "id": "peer-b", "standing": "dormant"}
    ]
  }
}
```

Use the actual stable seed IDs for `from` and `id`. A `form` action takes
the same `peer` object and no origin. A `succeed` action takes two distinct
IDs in `from` and archives both. `revise` accepts any combination of
`name`, `role` and `standing` (`active`, `dormant`, `excluded` or `archived`).
Use a short ASCII event name with letters, digits, hyphens or underscores.
One event may affect a given origin or revised unit only once.

The runtime offers each eligible origin a `share_for` argument on
`remember`. It accepts the event name with up to 1024 bytes of selected
text, including an empty choice. It excludes `store`. The actor can update
its offer until application. Membership and consumption of the selected
versions commit together. Only the fresh actor can read the contribution
and only with its own notes grant. Public records omit the text.

### Condition and frame

The following `condition.level` statement value defines a pool-wide quantity.
A signal's input and confidence range from 0 to 1. The estimate interpolates
between `at_zero` and `at_one`. Combine estimates by confidence, filling
weight below 1 with the initial level. At least one signal supplies an
ambient sample when the user has given no value.

```json
{
  "name": "capacity",
  "minimum": 0.0,
  "maximum": 1.0,
  "initial": 0.0,
  "signals": {
    "ambient": {
      "source": "surroundings",
      "at_zero": 0.0,
      "at_one": 1.0,
      "ambient": { "value": 0.0, "confidence": 1.0 }
    }
  },
  "zones": [
    { "name": "open", "from": 0.0 },
    { "name": "narrow", "from": 0.5, "limit": 1, "withhold": ["workspace"] }
  ]
}
```

The last applicable zone sets a ceiling on deliberation and can withhold
`message`, `relate`, `remember`, `workspace` or all `tools`. Withholding
affects both offers and dispatch. Existing permissions and budgets still
apply. `condition.scope` chooses `session` or `shared` for explicit signal and
frame choices. A shared choice stays within the current project and mode.

`condition.frames` supplies an `initial` name, a map of names to cues in
`choices`, a `disclosed` flag for giving peers the name and a `revisable`
flag for user selection. The cue accompanies the messages unchanged.

`condition.pace` maps a unit ID to `baseline`, `rise`, `recovery`,
`threshold` and optional `buildup` while held back. The rule ticks once per
completed turn in the session. An optional `hold` locks the level at or
above `at` until the next explicit input for `until_signal`. A retry observes
the recorded turn and never advances a second tick.

### Wordless influences, faces and speaking

An entry in `expression.influences` names a silent unit already defined
in `units.kinds`. Its `kind` is `pressure`, `image`, `mood`, `disturbance` or
`inhibition`. Only an image takes a `description`, up to 256 bytes. The
unit’s degree and raise or dampen effect apply once. The description
belongs to the person’s account of the reply. No actor receives it as a
message from a silent unit.

Each `expression.voices` value has an `as` field. Choose `whole`,
`when_addressed` (otherwise the whole), `on_behalf` with `of`,
`group` with 2–16 distinct `members` including the speaker, or `exchange`
with `with`. Use voiced part IDs throughout. Representing another part
requires an available peer and an authorized, attributed route. In an
exchange, both routes must pass. The second participant must be an
eligible speaker and needs a place within the turn’s limit. Without a
route or a place, the turn stops before either speaks. It then receives the
attributed public answer for one reply without tools. If that request
fails, the first answer stands and its label says who did not reply.
Selection and participation remain authoritative.

A face declares a short `name`, an initial setting `off`, `worn` or
`identified`, and two numbers from zero to one. The speaker receives
`outward` and `concealment` as presentation instructions. No setting
hides the evidence from the person. For example, a value of
`{"name":"calm","initial":"worn","outward":0.125,"concealment":0.75}`
can coexist with a higher reported activation. Neither changes the other.

`expression.observer` admits `process` or `public`. Only an explicit
request from the person invokes the observer. It has no authority to
send messages, act, select speakers or write into peer history.

### Awareness and influence of private notes

A `memory.items` statement value can classify project notes within a
holder's existing notes grant. Use the stable ID from `roles.seeds` as the
owner. For example, a mode with a `quiet` zone could declare two kinds.

```json
[
  {
    "owner": "peer-a", "name": "observation", "standing": "aware", "influence": 400,
    "rules": [
      {"name": "pause", "when": {"kind": "zone", "name": "quiet"}, "influence": 0}
    ]
  },
  {
    "owner": "peer-a", "name": "reminder", "standing": "implicit",
    "emphasize": "observation", "influence": 200
  }
]
```

An authorized holder may call `remember` with `text` and `item` alone,
such as `{"item":"observation","text":"Check the premise."}`. The
runtime attaches the origin. A holder cannot name another source, supply
an origin, disguise content, share a classified item through `store` or
select a successor with `share_for`. A plain note needs no `item`.
The owner needs project notes. Declaring its notes under `memory.personal`
while giving it a project item kind is refused.

Use up to 64 kinds and 256 rules overall. Identify each kind uniquely
within its owner and each rule within its kind. Names and owner IDs use up
to 64 ASCII letters, digits, underscores or hyphens. The first matching rule overrides
the declared `standing`, `influence` or both. The next request evaluates
the baseline again against recorded facts. There is no elapsed-time rule.

- `aware` puts the text in contention. `unattended` leaves the note
  available outside automatic recall. `barred` and `too_weak` keep it out.
- `implicit` adds weight to an already eligible kind held by that same
  owner. Set `emphasize` to its name only on a kind that can be implicit.
  Only the strongest such boost applies. Neither the implicit note nor a
  hidden-row count reaches the holder's request.
- Influence runs from 0 through 1000. Zero makes a non-barred item too weak
  to register. Plain notes weigh 500. After any boost the score caps at 1000.
  The highest scores among up to 256 recent rows enter the 16-note window.
  Newer rows win ties. With no matching kind, a classified note stays hidden.
- `zone` and `frame` match a declared `name`. `same_zone`, `same_level` and
  `same_frame` compare the present value with the stored one. `same_active`
  compares the active status of every declared unit in `units`, including
  silent states. Choose from 1 to 16
  distinct IDs per rule and up to 64 across a kind. IDs here use the same
  syntax as rule names.
- `after_signal` matches a newer supplied revision of the named signal in
  its declared scope. `stage` requires a known `track` and a positive
  `at_least` step. Candidate reads use the candidate's stages. A promotion
  or undo changes ordinary recall without rewriting the original.

The person's decision events identify the holder, kind, standing, score
and matching rule, including the track and step for a stage match. The note
stays readable by the person. A private correction retains its origin.
Explicit forgetting removes the active row together with that origin.

### Ties, carried contributions and waiting messages

These independent statement values use three synthetic peers. Wrap each
value in `{"standing":"value","value":…}`. Each statement also supports
explicit none. The built-in modes leave all three empty.

```json
{
  "memory.items": [
    {"name":"meal","owner":"a","standing":"aware","influence":500},
    {"name":"report","owner":"b","standing":"aware","influence":500}
  ],
  "memory.ties": [
    {"name":"lunch","subject":"event","accounts":[
      {"owner":"a","item":"meal","account":"lived"},
      {"owner":"b","item":"report","account":"contradicted"},
      {"owner":"c","account":"absent"}
    ]}
  ],
  "memory.carried": [
    {"name":"question","author":"a","holders":["b","c"],"disposition":"borrowed"}
  ],
  "condition.frames": {
    "initial":"wait","choices":{"wait":"Reflect.","open":"Discuss."},
    "revisable":true,"disclosed":false
  },
  "peering.holds": [
    {"name":"reply","sender":"b","recipient":"a","until":{"kind":"frame","name":"open"}}
  ]
}
```

A tie names one `event` or `person`. Each account is `lived`, `known`,
`contradicted` or `absent`. Only `absent` omits the owner's item kind.
At least two distinct voiced owners participate and at least one has an
item. Each kind belongs to at most one tie, with 128 accounts overall.
The runtime records only the owner's account on that owner's note.

With `memory.carried`, the author may call `remember` with just `carry`,
`to` and `text`. In this example, A can deliberately offer up to 8192
UTF-8 bytes to B. B sees the original author and `borrowed` or `unexamined`
alongside the sequence. B can use `pass_carried` with `slot`, `sequence`
and `to` to move it to C. The current holder can use `release_carried`
with `slot` and `sequence` to end recall. Passing preserves the original
author and wording. If contact requires consent, C must have accepted
both A and B on the current turn. An offer never accepts a private note reference.

A `peering.holds` route gates `peer_send`. Set `until` to a named `frame`
or `zone`, or use `{"kind":"stage","track":"practice","at_least":1}`
for a declared track. A closed route keeps one explicit message. Once
open, delivery waits for an eligible, independently scheduled request.
Contact consent must hold for that turn. The recipient must be able to
read its own history and see the sender's identity. Neither consultation
nor a dream triggers delivery. A message sent through an already open
route reports `queued` at dispatch. `delivered` is reserved for a
previously held message committed to the recipient's conversation.

Use up to 16 carried slots and 16 directed holds with unique names.
Each carried slot accepts up to 16 distinct holders. Use one hold per
directed pair. Transfers require voiced peers with project notes, the
current routing and visibility permissions and the applicable tool
grants. A second offer to an occupied slot in that session is refused.
Only the person can forget a waiting or released copy.

### Standing arrangements

These example values use three synthetic peer IDs. Each key in
`statements` takes the usual `{"standing":"value","value":…}` wrapper
around its value below. All four choices are optional.

```json
{
  "layout.regions": { "front": ["a", "b"] },
  "layout.order": {
    "tiers": [{ "region": "front" }, { "unit": "c" }],
    "return_after": 1
  },
  "layout.links": [
    {
      "from": { "region": "front" },
      "to": { "unit": "c" },
      "strength": 0.25,
      "effect": { "reach": { "distance": 0.5 } },
      "on_report": { "at_least": 0.8, "by": 0.25 }
    },
    {
      "from": { "unit": "a" },
      "to": { "unit": "b" },
      "strength": 0.5,
      "effect": "charge"
    }
  ],
  "layout.outside": [
    { "party": "person", "unit": "a", "on_input": 0.4, "after_reply": 0.2 }
  ]
}
```

A tier can name a single unit or a region. List two to 128 disjoint tiers of
eligible speakers. Unlisted peers form the final reserve. Automatic selection
offers the first available tier the ordinary participation budget. If no
draft succeeds, another tier can try within the remaining rounds and
shortlist places. The tiers after it go first. While a lower tier keeps its
opportunity, the tiers before it can then try as well. An explicit target
still takes precedence, as does an active focus unless `facing.precedence` is
`target_then_bids`. Focus then only breaks a tie within the open tier. A relationship has no tier of its own. A joint
voice competes when the open tier has all of its members. So does the
`activation` score of a newly engaged relationship under `target_then_bids`.
A designated voice and an order cannot be combined. A lower tier keeps its
opportunity for `return_after` completed turns including the first fallback.
Use 1 to reconsider the original tier next turn.

Each directed link joins disjoint endpoints. Reach requires strength at
least equal to distance, even outside relationship focus. A second link can
restrict the reverse path. All ordinary permissions still apply. An optional
`on_report` changes strength on settlement when the last accepted report of
any source member reaches the threshold. The adjustment applies once per
completed turn, clamped to [0, 1]. A resumed session uses the saved strength.
Changing the layout invalidates incompatible progress.

For coupling, use the highest available current activation in the source
region. A part that may not speak still counts as a source. Write `s` for
this signal and `g` for strength, both in [0, 1].
When a source signal exists, the four choices affect admitted targets as
follows.

- `suppress` multiplies a target's level by `1 − g × s`.
- `release` sets a floor of `g × (1 − s)`.
- `raise` sets a floor of `g × s`.
- `charge` adds `g × s`, capped at 1.

The runtime snapshots sources once, then applies links to targets in order,
before any prior-turn weighting. Mutual links do not recurse or send mail.

Use `person`, `group` or `surroundings` to name the other side of a
conversation. On admitted input the named unit gets the `on_input` floor
before coupling. If that unit delivered the previous text answer, the
`after_reply` floor applies instead. Only the recorded exchange matters.
The rule never classifies the input or stores a state for the other party.

### Relationship rules

A `peering.relationships` value lists only admitted kinds. A rule inherits
the reference values for omitted fields. This example admits pairs and lets
the first member address the second during focus.

```json
{
  "protection": {
    "instruction": "Give voice to the exchange between these two positions.",
    "presentation": "by_member",
    "max_members": 2,
    "sides": { "first": "offering", "others": "receiving" },
    "direction": "first_to_others",
    "address": { "from_outside": false },
    "focus_turns": 2,
    "activate": [{ "cue": "check both" }],
    "activation": 0.7,
    "end": [{ "report": { "side": "receiving", "at_least": 0.8 } }]
  }
}
```

Use a nonblank instruction on one line of at most 2,048 bytes.
`min_members` and `max_members` narrow the two-to-four range for protection,
polarization and alliance. A mode can also supply a lowercase ASCII name
with up to 32 letters, digits, dashes and underscores, starting with a letter.
Person and runtime labels are reserved. Give a named kind its own
instruction and member limits from 2 to 128.
The active roster and `max_parts` still apply. Resolve names through
`profile.peering.edges().kind(name)` before proposing a relationship. The first
member follows the active proposal order. A fresh focus uses the first
member from formation for links with named sides. An older link without a
saved order uses canonical order until an ordered proposal establishes its
first member. A directional rule needs two distinct side names.
`address` switches for `members`, `to_outside`, `from_outside`, `outside` and
`relationship` default to true. Other policies may still deny a route.
`by_member` adds visible names and sides to the default `drafts` presentation.
The reference focus lasts three completed turns. An optional score in 0–1
applies when an activation condition matches. Conditions match any listed
literal substring or fresh member report, with up to 32 conditions in total.

An edge's `public_voice` defaults to `independent`. Choose `members_only`
to leave public answers to individual voices, or `joint` to admit a shared
answer on current agreement. Both choices refuse a direct request to the
relationship before sending it anywhere. Focus can still bring the members
into deliberation. Neither choice accepts a preset `activation` score.

With `joint` each member may call `joint_bid` in ordinary deliberation.
Supply the listed `relationship` ID, an exact `statement` of one trimmed
line up to 512 UTF-8 bytes, and a positive `level` up to one. Each action
uses the ordinary tool budget. The latest accepted proposal replaces that
member's previous one for this turn. All members must have contributed,
be eligible and able to share attributed words, and offer identical text.
Their least level competes against the individual bids. A winning group
receives the explicitly offered words. The members keep their own drafts.
An earlier answer, silence or a partial agreement cannot authorize another.
Added input or newly activated project instructions withdraw all proposals.
Each affected member is told and can offer again in a remaining round.
Input that arrives once a reply has begun leaves the chosen speaker in place.
No round remains by then, so a later handoff in that turn cannot select a
group on its earlier agreement.

For example, a mode with voiced peers `a`, `b` and `c` could replace the
reference kinds with this value for `peering.relationships`.

```json
{
  "chorus": {
    "instruction": "Carry the initial phrase into the responses.",
    "min_members": 3,
    "max_members": 3,
    "sides": { "first": "opening", "others": "responses" },
    "direction": "first_to_others",
    "blends": [{
      "name": "series",
      "members": {
        "a": { "degree": 0.1, "expression": "Conclude with c's phrase." },
        "b": { "degree": 0.8, "expression": "Open with a question." },
        "c": { "degree": 0.1, "expression": "Respond to b." }
      }
    }],
    "conflict": { "matter": "speed", "scope": "shared", "endings": ["agreement", "limit"] }
  }
}
```

A blend applies only to the exact member set. Use a distinct name and set
for each blend. Each degree is greater than zero and at most one. Each
expression fits one line of 256 bytes. Kuru supplies the combination when
all its members are visible and records each degree behind the single voice.

The conflict's public `matter` uses an identifier like `speed`. Its scope
is `session` or `shared` within the project and mode. The initial sides
stay fixed for this matter across focus changes. With `end_conflict`,
`agreement` needs every member, `confrontation` needs the first side and
at least one responder, `limit` needs one member and `third_position`
requires the relationship voice. An empty `endings` holds the matter open.

To keep an open dispute from generating repeated checks, set
`single_exchange` to `true` inside `conflict`. While the matter is open, its
members share one `peer_work` assignment or speaking consultation per turn
in either direction. A new round, handoff or changed offer does not renew it.
A request made earlier in the turn, before the matter opened, does not count.
A job counts when admitted, even if its recipient cannot complete it. Each
applicable conflict and all ordinary gates must allow a request.

A one-way contribution during deliberation, a held message, a request for
consent and a member's own workspace check use their usual limits. Omitting
`single_exchange` or setting it to `false` keeps ordinary turn limits alone.

To require agreement on specific words, set `endings` to `["agreement"]`
and add `terms` to that conflict. Every member submits the same terms
with `end_conflict`. Each field is a single trimmed line of 1–256 bytes.

| Conflict `terms` | Example `terms` argument |
| --- | --- |
| `condition` | `{"kind":"condition","condition":"Retain the original until the copy opens"}` |
| `compromise` | `{"kind":"compromise","aim":"Keep shipping","limit":"No destructive changes","open":"Who maintains the copy?"}` |
| `tested_alternative` | `{"kind":"tested_alternative","alternative":"Use the existing copy","check":"Read its version marker"}` |

A member can revise its offer while the matter is open. Only a fingerprint
of the latest offer per member remains on an open record. Use permitted
contact to share a proposal. The settled record contains the agreed words
and who confirmed them. Only members and their group can receive it in
context while that relationship has focus. Offering and revisiting terms
require current attributed routes to the group and any required consent.
Public interaction notices and tool arguments omit the terms.

For `tested_alternative`, one member must offer the alternative, run a
permitted `file_read` or successful `shell` command and receive its result.
That member must repeat the same offer after seeing the result while the
offers match, in the same turn. Check one thing at a time. A new request
from the person resets pending observations. Ordinary permissions and
budgets apply. The record names the tool used and the member's judgment.
It does not include the result or establish that the judgment is true.

A `peering.consent` value such as `{"contact":"decline","work":"hold","join":"decline"}`
requires an explicit `ask_consent` before sending a message, handing off
work or proposing membership. The peer answers `accept` or `decline` in
a tool-free consultation. Only an exact acceptance counts. A refusal,
unclear response or `withdraw_consent` blocks the step. With `decline`,
the requester can explicitly ask again. With `hold` it must wait for the
next turn. A grant covers one requesting identity, recipient and step and
expires at turn end. Existing delivery, visibility and tool rules still apply.

For `work.apparent_origin`, `{"a":"b"}` lets `a` perceive its own draft
as coming from `b` when attribution is allowed. Only that speaking copy
uses `perceived_sender`. The event identifies `a` as the author and `b`
as the apparent source. Giving a contribution a false author or changing
its recorded text fails `runtime.truthful_record`. Declaring standing
command fails `runtime.equal_peers`.

Resolution reports a list of refusals, each with a statement path, rule, origin
and explanation. For example, an out-of-range history weight names
`facing.history` and `runtime.current_signal`. Unknown statements fail
`declaration.known`. Missing mandatory input and another identity's private
history remain outside the authority of a mode.

The optional `claims` map uses the same keys as supplied statements. Each
entry has a nonempty `sources` array, optional `disputed_because` text and
an optional `departure` with an applicable `rule` and a human-readable
`reason`. For example, a framework that proposes a permanent manager can
record a departure under `runtime.equal_peers`. Use `replace_contested` to
check a different statement and its own account without changing the rest.
A rejected replacement leaves the original intact. These records are for
human inspection and do not enter requests or grant capabilities.

## Development and experience

Each track has its own `name`, `subject` and ordered `steps`. A subject can
be a mode, part, theme, pair of voice IDs in ascending order or relationship.
Each dream evaluates only the next step. Its `standing` defaults to
`in_progress` and may be `stalled` or `reopened`. A step may use
`completed-turns`, `elapsed-since-dream` or a standing `finding`. The
`misfit` and `contradiction` conditions need a fresh finding from the named
actor. A `finding` on a step with roster effects also requires a fresh
turn report. Both increments and these conditions consume the version seen
on that dream. The two forms of observation use distinct codes per actor.

A step's `effects` may contain `form` or `revise` entries from `units.roster`.
A revision targets a declared voice by ID and may change its role or set
its standing to `active`, `dormant` or `archived`. Declare one effect per
identity in a stage. The resolver checks each independent track. The
runtime then checks the actual combined roster and required roles before
publication. Steps cannot split peers or transfer contributions.

For a mode with a voice `a`, this entry in `statements` moves the
threshold in signed increments.

```json
{
  "memory.experience": {
    "standing": "value",
    "value": [
      {
        "field": { "kind": "threshold", "part": "a" },
        "minimum": 100,
        "initial": 300,
        "maximum": 700,
        "changes": [{ "finding": { "actor": "a", "code": "moved" }, "by": 200 }]
      }
    ]
  }
}
```

Signal values use integer thousandths from 0 to 1000. Kuru multiplies
current activation by `strength`, caps it at `range` and drops signals
below `threshold` after arrangement influences and before historical
weight. A missing signal stays missing. `capacity` omits `part` and limits
the shortlist in whole peers, from one through the active roster ceiling.
It intersects the current participation and condition limits. Target,
focus, eligibility, fallback and permission rules still apply.

A declaration can have up to 255 steps and increment causes combined
and up to 255 membership effects. When several increments apply, declaration
order determines the result and each change stays inside its own bounds.
A later declaration can leave recorded fields unused. Existing values
outside a newly selected bound require correction before use.

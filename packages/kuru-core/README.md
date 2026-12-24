# kuru-core

Shared framework profiles, extensible provider messages and layered configuration.
Each built-in member is a capable peer with complementary
working tendencies. Frameworks are computational interpretations of historical
psychological models, without clinical or sentience claims. The IFS profile
includes multiple managers, firefighters, and exiles. Jungian collective memory
is scoped to the project in v1.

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

## Who can speak

Use the stable roster ID or the exact declared role in a voice reference.
Eligibility restricts speakers independently of the rule used to pick one.
A designation and its optional fallback must both have eligible holders and
cannot identify the same part. Multiple holders follow the authored order,
then ID. A retired or unavailable voice and a requested draft that failed
require the declared fallback. With none, the turn fails and identifies the
missing voice. Direct admission can skip the draft entirely. The
`facing.fallback` statement only controls ties without a usable signal.

A continuity margin between zero and one allows the previous completed
speaker to continue when its positive current score falls within that
distance of the lead. The reference peer rule uses the current maximum and
the previous speaker to resolve ties. Direction follows `facing.precedence`.
A designation changes neither the available sources nor the tool policy.
Set visibility and contribution rules separately.

A Rust `FacingPolicy` receives the applicable target and focus, live identities,
eligible candidates, current scores, last completed speaker and authored
order. Return a `FacingDecision` with a speaker, a private reason and a static
public rule. Give the policy a stable public ID. Both public labels start
with a lowercase ASCII letter and use up to 48 lowercase letters, digits
and hyphens. The runtime checks the decision against liveness, direction,
admission and current signals before a hook can observe or stop it.
A stopped hook has a live observation only. A dispatched choice records the
labels and fallback cause in the existing selection event. See
[architecture](../../docs/architecture.md) for persistence and replay.

`DeclaredMemory` also accepts an optional `ConsolidationPlan` and ordered
`development::DevelopmentTrack` steps. These are closed data declarations.
The runtime checks static plans before candidate creation, then checks the
selected plan against the captured active parts. Pure development evaluation
uses recorded observations and earlier stages. A stage can select a plan or
inform another policy's decision. Membership, permissions and persistence stay
under the usual runtime checks. Leaving both fields out keeps the reference
plan and disables development.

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

| Statement | Value and default | Effect of none |
| --- | --- | --- |
| `roles.seeds` | Full ordered parts with canonical equal-peer instructions, using the framework seeds by default | Required |
| `roles.order` | Permutation of seed IDs, in seed order by default | Required |
| `roles.required` | Roles that must stay covered, initially all seed roles | Required |
| `peering.direct` | Allow direct contact between active peers, on by default | Disable direct contact |
| `peering.relationships` | Map of admitted kinds to edge rules, defaulting to all three reference kinds | Refuse relationships |
| `flow.contributions` | Include eligible own or member drafts, on by default | Omit shared drafts |
| `models.codex_parts` | Map stable IDs to a Codex `model` and optional `effort`. Personal selections take priority | Inherit the project pair |
| `work.order` | `deliberate_then_speak` by default or `direct` to admit recipients without requesting drafts | Required |
| `work.workspace` | `every_part` by default, or `none` | No workspace tools |
| `work.handoffs` | `parts` by default, or `none`. Worker declarations require an available worker pool | No handoffs |
| `work.results` | `requester` by default, or `speaker` | Required |
| `work.speaker_inputs` | `own_or_members` by default, `none`, or `all_contributions` when the flow allows sharing | Omit contributions |
| `work.background_results`, `work.background_takeover` | `initiator_only` by default, or `active_peers` | Initiator only |
| `facing.eligible` | `all` by default, or `{"only":[{"id":"…"},{"role":"…"}]}` from this roster | Required |
| `facing.dynamic` | `peers` by default, `{"continuity":{"margin":0.1}}`, or `{"designated":{"speaker":{"role":"…"},"fallback":{"id":"…"}}}` | Peer choice |
| `facing.source` | `report` by default or `{"report_or_draft": 0.25}` with an authored level in the unit interval | Required |
| `facing.history` | Optional prior weight strictly between zero and one and a positive number of completed turns, for example `{"weight": 0.3, "turns": 3}` | No carryover, also the default |
| `facing.precedence` | `target_then_focus` by default, `focus_then_target` or `activation_then_target_then_focus` | Required |
| `facing.fallback` | `authored_order` by default or `stable_id` | Stable identity order |
| `facing.passing` | `fixed` by default or `after_report` | Keep one speaker |
| `visibility.history`, `visibility.notes`, `visibility.transcript` | Independent switches for own history, own notes and the public transcript, each on by default | Omit that optional source |
| `visibility.withhold` | Ordered source or attribution restrictions by actor and completed-turn interval, default empty | No additional restrictions |
| `memory.stores` | Named shared stores with explicit readers and writers, default empty | Keep stores private |
| `memory.consolidation` | Plan with participants, prompt, phase and proposal limit, default own history | Use the reference consolidation plan |
| `memory.proposals` | Maximum suggestions per participant, zero to two. Defaults to the selected plan's limit or two. An explicit limit must agree with the plan and bound each stage. | Consolidate without membership suggestions |
| `memory.development` | Named tracks and validated stage conditions with optional plans, default empty | No stage changes |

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
`min_members` and `max_members` narrow the two-to-four range. The first
member follows the active proposal order, falling back to canonical order
for a fresh focus. A directional rule needs two distinct side names.
`address` switches for `members`, `to_outside`, `from_outside`, `outside` and
`relationship` default to true. Other policies may still deny a route.
`by_member` adds visible names and sides to the default `drafts` presentation.
The reference focus lasts three completed turns. An optional score in 0–1
applies when an activation condition matches. Conditions match any listed
literal substring or fresh member report, with up to 32 conditions in total.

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

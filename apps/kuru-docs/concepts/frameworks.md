# Frameworks

A framework gives Kuru its starting parts, their roles, and the perspectives their instructions encourage. Each part can act, ask a peer for work and become the speaking identity.

Choose a framework with <kbd>F4</kbd>, `/mode`, or `--mode`. The choice is independent of the inference provider, model, and tools. Terminal selections are remembered for the current project.

The four built-in frameworks have reference policies for roles, peer contact,
turn flow, speaker choice, visibility, and memory. These describe decisions
while Kuru's runtime keeps control of tool permissions, resource limits, and
private histories.

A mode can explicitly turn off an optional behavior or leave the choice
open. An open choice uses a named default. The activity trace lists those
defaults and any rules that required a departure from the framework.
Sources and explanations of disputed claims stay out of the parts' prompts.

<FrameworkPortrait />

## States and centres

A mode can represent a state, process or drive as a number between 0 and 1.
For example, a state at 0.8 can raise a peer's activation to at least 0.8.
A silent state receives no model request and keeps no private history.
The activity view shows its degree. The number describes the mode's own state.

A mode can name a member as its centre, describe a centre outside the
group by degree, or have no centre. Members can also form inner groups
that limit direct messages from outside. Neither the centre nor the
holder of an inner group can supervise the others.

## When membership changes

Use `/units` to see public names, roles, stable IDs and standing. For example,
`/units archive Planner` removes Planner from active work if another part
still covers the role. `/units restore Planner` brings the same part back.
Dormant and excluded parts also keep their IDs and private memory.

A mode can list named events under `/units`. Run `/units apply EVENT` to
request all the changes in one event. A division requires the origin to
choose its contribution. A succession requires both origins. Each can
choose an empty contribution. The new peer starts with a fresh ID and
receives only those contributions. Both originals retire on succession.

Use `/units undo ID` with one affected ID to reverse the full event.
Kuru keeps the new identities archived. A later change to any participant
can prevent reversal. Unrelated changes and conversations remain intact.

## What shaped a reply

A mode can label a reply with the selected speaker and how they speak.
For example, `[South · for West]` means South answered on West’s behalf.
A speaker can also speak as the whole, as themselves when addressed
directly or through `/focus`, or for a named group. In a public exchange,
both speakers’ words appear separately under their own names.

Use `/drivers` when idle to inspect the latest recorded reply or
`/drivers 3` to inspect the third one in this session. Look here for
contributions, modeled conditions, frames and wordless influences. An
image, mood, pressure, disturbance or inhibition can change another
unit’s activation without sending it a message. The record shows the
source, strength and effect, without private drafts or notes. A reply
that predates recording has no reconstructed history.

Use `/face` to see any declared faces and their settings. For a unit
with a face, `/face ID wear` adopts it, `/face ID identify` treats it as
the whole position and `/face ID drop` sets it aside. These choices are
local to this session. The record keeps the outward intensity, degree of
concealment and any reported inner activation separate. If they differ,
it says so. Changing a face leaves earlier replies intact.

If the mode declares an observer, `/observe` makes one additional
request to the configured provider about the last completed reply.
The process view sends counts of deliveries and speaker choices. The
public view sends the final answer, up to 32 KiB. The observer receives
no tools, instructions from the project, conversation history or private
notes. Its response appears only for you. It cannot enter another turn.
Normal usage charges and cancellation apply.

## Modeled conditions

Use `/condition` while idle to see whether the current mode defines a
condition for the whole pool. A condition can limit how many peers deliberate
or withhold particular tools from everyone. A frame gives each peer a cue
alongside the original messages. You can see the current cue even if peers
don't receive its name.

For example, if the mode lists a signal called `ambient`, enter
`/condition signal ambient 0.8 0.5`. The first number is the input and the
second is your confidence. Both range from 0 to 1. Kuru shows the input,
the mode's estimate and the confidence separately. These are modeled values.
Kuru doesn't use a sensor or assess your health.

If the mode offers alternatives, use `/condition frame NAME` to select one.
The display tells you whether the choice applies to this session or to all
sessions using the same mode in this project. Changes apply on the next
turn. Inspection and changes send no prompt.

A mode can also set a pace for each peer. A completed turn advances the
level once. You can see its baseline, current level and any signal needed
to release a hold. No clock runs between turns.

## Profiles and guided exercises

A **conversation profile** sets how parts are asked to talk with you. Kuru
ships one profile, `default`. Use `/profile` to list choices, or
[write a profile](../reference/configuration#conversation-profiles) and
select it with `/profile NAME` between turns. The header shows your choice.
It applies from the next turn and leaves the framework, tool access,
visibility and any exercise unchanged. Resume restores the choice. A new
session or fork starts with the last profile you chose in this project.

Use `/exercise` to check what the mode offers. The built-in modes have
no guided exercises. When one is available, `/exercise NAME` starts it in
this session. Kuru shows the current step, completed turns and limit.
Press <kbd>Ctrl</kbd>+<kbd>Q</kbd> or enter `/exercise exit` to leave.
Leaving during a turn cancels it and keeps your history, notes and focus.

Only completed turns advance the recorded step. Resume continues where
you left off. Forks need their own opt-in. Completion, the turn limit, a
mode change or your exit ends the exercise. The session records the last
step and the reason it ended.

## Internal procedures

A mode can give a named matter priority over the most active one,
either in a fixed order or by the largest unmet target. Kuru chooses
among eligible speakers and records the decision in activity.

A **procedure** orders the peers' own work. Your sessions in this
project and mode share its progress. Use `/procedure` to refresh the
status. The top row shows a running procedure. Press
<kbd>Ctrl</kbd>+<kbd>Q</kbd> or enter `/procedure stop` to cancel
your current turn and stop the procedure. Another session's current
turn may finish. Later turns honor the stop.

Any exercise you choose takes precedence in your session, including
the exit key. Internal work never opts you into an exercise. The
built-in modes currently have no procedures.

## Who can see what

Each part has private history and notes. A relationship has its own memory.
Kuru checks which sources a part may read before assembling a request or
condensing older history. Shared stores, when declared, name their readers and
writers separately. Removing access leaves the original records intact.

A framework can limit which peers a part knows about, which messages reach it
and whether the sender is named. You can still inspect the parts yourself.
When a rule withholds something, Kuru identifies the part, source and rule
beside the answer. The notice contains no withheld content and stays out of
the conversation. The four reference frameworks keep their existing access.

## Who can act

In every built-in framework a part can use [permitted workspace tools](../reference/tools)
before Kuru selects a speaker. For example, Reality can check a file and ask
Standards for a second check while Desire ultimately answers. Each operation
still needs its usual permission. Tool cards show the part responsible.

A part can send a message with `peer_send` or ask another part to complete a
task with `peer_work`. The recipient can use tools and pass work on. Results
go back to the requester. Transfers and calls draw from one turn allowance.
Each part keeps its private history. The speaker receives its own draft, or
the members' contributions when a relationship speaks.

A mode can require consent before a part sends a message, assigns work or
proposes a group. Kuru asks the recipient about the step alone. A refusal,
no answer or a withdrawal blocks delivery. The mode can let the sender ask
again or require it to wait until the next turn.

A mode can also let a part perceive its own idea as coming from another.
Activity and the completed reply identify the true author and the apparent
source. The other part receives no message or additional history.

Use `/relate alliance ID,ID` with two IDs from `/parts` to hear their shared
perspective. The reference profiles keep that focus for three completed turns.
You can release it with `/focus auto`. Reversing the IDs preserves the
relationship's history. A framework can use the order to assign sides, limit
who may send messages or choose when another relationship takes over.

## Who speaks

An explicit target takes priority, followed by an active focus. Otherwise,
Kuru compares activation reports from eligible peers in this turn. A reported
zero counts. A peer that stayed silent has no score, even when it reported a
high value earlier. If several peers share the highest score, the previous
completed speaker continues when it is among them.

When nobody reports, or a tie remains, Kuru follows the framework's authored
order. Each built-in framework keeps that speaker through the rest of the turn.

| Framework | First authored choice |
| --------- | --------------------- |
| IFS       | Self                  |
| Polyvagal | Connection            |
| Freudian  | Desire                |
| Jungian   | Continuity            |

Kuru skips a missing or ineligible built-in and checks the later parts in the
order shown in each framework's table below. The speaker-selection event records
`mode-authored-order` for this choice. When none of the tied eligible candidates
is in the built-in authored list, as in a dream-only tie, stable identity order
decides and the event records `stable-id-order`.

Authored order is a deterministic fallback for one turn. It does not make the
selected part a supervisor or grant it authority over its peers.

## How a mode chooses a voice

The four profiles use peer choice. A mode can also favor continuity when
the previous speaker still scores close to the current leader, or designate
an eligible identity or role. If the designated voice is unavailable or
fails a required draft, the mode must supply a fallback or the turn fails.
A flow may deliberately skip drafting. None of these choices gives a speaker
control of other parts, access to their private histories or extra tools.

The activity view identifies the dynamic, the rule and any fallback for
each speaking dispatch. A stopped dispatch appears only as a live hook
observation. A completed turn keeps the original choices on replay.

## How a mode can arrange peers

A mode can offer the first draft to one unit or a group. If everyone in
that group is unavailable or fails to draft, the next group can try
within the same budget. The mode says when to return to the earlier
group. Direct requests and active focus keep their priority. Each peer
still decides what to contribute.

A mode can also limit reach in one direction. A current report may
change the strength of that link for future turns. A strong link still
needs permission to deliver the message.

One unit's current signal can lower or raise another's activation without
sending a message. The runtime reads both signals before applying either
change. A mode can also respond to an input or to a follow-up after a
particular unit answered. Naming the other side as a person, group or
surroundings records only that exchange. Kuru infers no personal state.

These are optional rules for mode authors. The four reference modes
keep their existing selection and delivery rules.

## IFS {#ifs}

```sh
kuru --mode ifs
```

The default framework gives preparation, protection, recovery, vulnerable stakes, and aspirations their own voices. Its open orbital portrait represents parts in relationship.

| Part      | Role        | Tendency                                                        |
| --------- | ----------- | --------------------------------------------------------------- |
| Self      | self        | Bring curiosity and clarity; integrate perspectives when useful |
| Planner   | manager     | Anticipate dependencies and prepare practical steps             |
| Guardian  | manager     | Notice boundaries, commitments, and preventable failures        |
| Responder | firefighter | Address immediate friction with useful action                   |
| Restorer  | firefighter | Find reversible recovery paths after errors or overload         |
| Witness   | exile       | Remember vulnerable stakes and overlooked costs                 |
| Hope      | exile       | Keep aspirations and neglected possibilities in view            |

Self can be challenged or replaced as the speaker. The architecture does not give it ownership of the pool.

## Polyvagal {#polyvagal}

```sh
kuru --mode polyvagal
```

Three flowing traces accompany three modeled tendencies. The framework can bring engagement, urgency, and conservation into the same discussion.

| Part         | Role          | Tendency                                           |
| ------------ | ------------- | -------------------------------------------------- |
| Connection   | ventral_vagal | Favor engagement and clear collaboration           |
| Mobilization | sympathetic   | Bring alertness and purposeful action              |
| Conservation | dorsal_vagal  | Notice overload and suggest simpler recovery paths |

These are computational roles, not measurements of anyone's nervous system.

## Freudian {#freudian}

```sh
kuru --mode freudian
```

An open triangle represents three perspectives that can negotiate rather than collapse into a single viewpoint.

| Part      | Role     | Tendency                                                              |
| --------- | -------- | --------------------------------------------------------------------- |
| Desire    | id       | Generate possibilities and direct expressions of what would be useful |
| Reality   | ego      | Test proposals against evidence and practical constraints             |
| Standards | superego | Make values, commitments, and quality expectations explicit           |

Reality participates as a peer; it is not a manager of Desire and Standards.

## Jungian {#jungian}

```sh
kuru --mode jungian
```

A rosette accompanies recurring patterns, contrasting perspectives, and continuity across work.

| Part       | Role                   | Tendency                                                            |
| ---------- | ---------------------- | ------------------------------------------------------------------- |
| Continuity | ego                    | Track commitments and the current working identity                  |
| Interface  | persona                | Attend to how the work is communicated and received                 |
| Shadow     | shadow                 | Explore neglected assumptions and avoided tradeoffs                 |
| Bridge     | anima_animus           | Connect contrasting perspectives without assigning traits by gender |
| Collective | collective_unconscious | Work with recurring motifs and available project knowledge          |

Collective's durable memory is scoped to the project in this version. It does not have implicit access to other projects or a universal shared memory.

## What changes over time

These tables describe the built-in membership. [Dreaming](./sessions#dreaming) can add or retire members within validated bounds, while retaining at least one active part for each role. [Relationships](./memory#relationships) can bring two to four parts together as a temporary speaking identity with its own history.

Kuru uses psychological frameworks as software interpretations. Roles influence the work; their modeled states do not establish sentience, diagnose a person, or provide clinical treatment.

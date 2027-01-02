# Frameworks

A framework gives Kuru its starting parts, their roles, and the perspectives their instructions encourage. Each part can act, ask a peer for work and become the speaking identity.

Choose a framework with <kbd>F4</kbd>, `/mode`, or `--mode`. The choice is independent of the inference provider, model, and tools. Terminal selections are remembered for the current project.

<FrameworkPortrait />

The built-in frameworks have policies for roles, peer contact,
turn flow, speaker choice, visibility, and memory. These describe decisions
while Kuru's runtime keeps control of tool permissions, resource limits, and
private histories.

A mode can explicitly turn off an optional behavior or leave the choice
open. An open choice uses a named default. The activity trace lists those
defaults and any rules that required a departure from the framework.
Sources and explanations of disputed claims stay out of the parts' prompts.

For a custom cast and speaking rules, [write a mode file](/reference/authored-modes). Use `kuru modes` to see which definitions your project can use.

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
both speakers’ words appear separately under their own names. If the mode
requires consent for contact, the second speaker must agree before Kuru
sends them the first answer for a reply. Without that agreement, or if the
second speaker can't reply, you keep the first answer with a label such as
`[South · no reply from West]`.

Use `/drivers` when idle to inspect the latest recorded reply or
`/drivers 3` to inspect the third one in this session. Look here for
contributions, modeled conditions, frames and wordless influences. An
image, mood, pressure, disturbance or inhibition can change another
unit’s activation without sending it a message. The record shows the
source, strength and effect, without private drafts or notes. It also
names a contributor whose draft did not fit. A reply that predates
recording has no reconstructed history.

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

Use `/condition reset` while idle to clear every signal you supplied and
return to the mode's ambient inputs and initial frame. This can also
recover a mode after an edit removes a saved signal or frame. Check the
scope first. In shared scope the reset affects future turns in all sessions
using this mode in the project. Past turns stay intact and a hold still
needs its declared signal. Kuru refuses to overwrite a record it cannot
interpret safely.

Resetting does not resend a message. If a condition mismatch stopped
your last prompt before dispatch, use `/retry` when you want to send it.

A mode can also set a pace for each peer. A completed turn advances the
level once. If you address one peer, the others can recover toward their
baselines. Buildup applies when the mode holds a peer back. You can see
each level and any signal needed to release a hold. No clock runs between
turns.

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
the conversation. Each built-in keeps its private sources separate.

If you enable the [personal profile](./memory#personal-profile) for
this project and approve the recipient, each active part in all six
built-in modes can use entries you've confirmed. Any of them can suggest a
correction. Check the source and wording in `/personal profile` before
confirming a change. Private notes stay in the project.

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

A mode can also let a part give a [temporary worker](../reference/tools#temporary-workers)
a brief. The worker can return a result, but it has no place in the
roster, private part memory, relationships or speaking turn.

A mode can also allow one directed question during a turn. A rule for
backups might be useful but leave “Was this backup verified?” open.
If a clarification was requested and the mode allows it, the recipient
can answer the same question once more within the remaining rounds.
Kuru compares the requested and returned kinds of answer. The reasoning
and evidence still need review.

A mode can require consent before a part sends a message, assigns work or
proposes a group. Kuru asks the recipient about the step alone. A refusal,
no answer or a withdrawal blocks delivery. The mode can let the sender ask
again or require it to wait until the next turn.

A mode can limit an open disagreement to one request for work or advice
between its members per turn. If one asks for a check, the other can still
contribute a finding or inspect a file independently. The limit applies in
both directions and lasts through a handoff.

A mode can also let a part perceive its own idea as coming from another.
Activity and the completed reply identify the true author and the apparent
source. The other part receives no message or additional history.

Use `/relate alliance ID,ID` with two IDs from `/parts` to focus an alliance.
That focus normally lasts for three completed turns.
You can release it with `/focus auto`. Reversing the IDs preserves the
relationship's history. A framework can use the order to assign sides, limit
who may send messages or choose when another relationship takes over.

## Who speaks

An explicit target takes priority. In each built-in mode, a part can
report how relevant it is to this request and why. The highest current
bid wins after any task weighting. Active focus breaks a tie at the top.
New evidence can change the speaker until the answer starts.

A reported zero counts. A silent peer has no score in any framework.

When nobody reports, or a tie remains, Kuru follows authored order among
eligible participants. Once the reply begins, the speaker stays with it.

| Framework              | First authored choice |
| ---------------------- | --------------------- |
| IFS                    | Self                  |
| Polyvagal              | Connection            |
| Freudian               | Desire                |
| Jungian                | Continuity            |
| Transactional Analysis | Inheritance           |
| Dialogical Self        | Maker                 |

Kuru skips a missing or ineligible built-in and checks the later parts in the
order shown in each framework's table below. The speaker-selection event records
`mode-authored-order` for this choice. When none of the tied eligible candidates
is in the built-in authored list, as in a dream-only tie, stable identity order
decides and the event records `stable-id-order`.

Authored order is a deterministic fallback for one turn. It does not make the
selected part a supervisor or grant it authority over its peers.

## How a mode chooses a voice

The built-in profiles use peer choice. A mode can also favor continuity when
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

These are optional rules for mode authors.

## IFS {#ifs}

<!-- @include: ../guide/everyday-use.md#launch-options -->

<!-- kuru-provider -->

```sh
kuru --mode ifs
```

The default framework gives preparation, protection, recovery, vulnerable stakes, and aspirations their own voices. Its open orbital portrait represents parts in relationship.

| Part      | Role        | Tendency                                                 |
| --------- | ----------- | -------------------------------------------------------- |
| Self      | self        | Bring curiosity and clarity to a possible synthesis      |
| Planner   | manager     | Anticipate dependencies and prepare practical steps      |
| Guardian  | manager     | Notice boundaries, commitments, and preventable failures |
| Responder | firefighter | Address immediate friction with useful action            |
| Restorer  | firefighter | Find reversible recovery paths after errors or overload  |
| Witness   | exile       | Remember vulnerable stakes and overlooked costs          |
| Hope      | exile       | Keep aspirations and neglected possibilities in view     |

### How a recovery decision works

Suppose a migration failed halfway through and you ask whether to roll back.
Restorer looks for a reversible repair. Guardian asks whether a rollback
would erase new writes. Witness can name what people stand to lose or ask
for a check without revealing the private concern that prompted it. If you
address one part directly, it can get to work without an opening discussion.

IFS invites up to three parts for the first round. A focused relationship
and waiting messages get priority. A short request about failure or rollback
favors the three voices above. A first discussion without a matching cue
favors Self, Planner and Witness. After a missed discussion, a waiting
part can take the last ordinary place even if the same request keeps
coming up. Longer waits come first, then the order in the table.
A permitted handoff or active relationship can bring another part into a
later round under the same budget. That includes the members of a focused
group that the first round had no place for.

- In a **protection**, put the protector first. While focused, the link
  carries messages from that part toward the protected stake. It grants
  no right to read a private note. A fresh bid of at least 0.5 from
  the protector can call the other side into the discussion.
- In a **polarization**, either side can bring in the other with a fresh
  bid of at least 0.5. Competing strategies can remain in disagreement.
  To settle it, every member must offer the same concrete condition, such
  as preserving a copy of all writes before a rollback. The relationship
  keeps their agreed condition.
- In an **alliance**, each member must support the same words in this turn.
  The group's bid counts at the lowest level any member offered. To invite
  a group, focus it. Address a member to hear from that individual.

A protector can record its prediction and compare it with what happened.
Each part keeps its own history. When a decision settles or evidence
changes, a part can record that finding. A dream can then propose a
[private digest](./memory#dream-digests) of its own older notes. The
originals remain available. A dream may suggest a roster change while
keeping each role represented. A shared decision never opens another
part's history.

The [IFS Institute's outline](https://ifs-institute.com/resources/articles/internal-family-systems-model-outline)
informs these roles and relationships. The literal existence of inner parts
and their universality are disputed. Here Self brings curiosity to a
decision and holds the same authority as every other peer. None of the
roles imply that you have experienced trauma.

## Polyvagal {#polyvagal}

<!-- kuru-provider-follow -->

```sh
kuru --mode polyvagal
```

Three flowing traces represent responses that can overlap. One part can
ask who needs an update while another checks a recovery step.

| Part         | Role          | Tendency                                           |
| ------------ | ------------- | -------------------------------------------------- |
| Connection   | ventral_vagal | Favor engagement and clear collaboration           |
| Mobilization | sympathetic   | Bring alertness and purposeful action              |
| Conservation | dorsal_vagal  | Notice overload and suggest simpler recovery paths |

A new Polyvagal roster starts with one part per role. Dreams consolidate
memories without adding or retiring parts. If an earlier project already
has a different roster, Kuru keeps those parts and their histories.
Reopening the project keeps retired parts inactive. If a
[combined mode](/reference/authored-modes#combine-modes) used the earlier
Polyvagal definition, start a fresh session for that combination. A saved
combination requires the same member definitions to resume.

### How a checkpoint changes the work

Say a migration failed halfway through and you need to decide whether
to roll back. On a fresh discussion, Mobilization looks for a reversible
step. Conservation can question the cost of another change. A successful
check can bring Connection in to coordinate a decision. The check shows
what ran. The parts still need evidence that the copy is complete.

Kuru usually asks two voices first. An address, active relationship,
waiting message or a part due to return can change the starting pair.
An exact request such as “List the current directory” can go straight
to Mobilization. Mentioning that action in a longer request keeps the
ordinary discussion.

- “Slow down” or “keep it simple” invites Conservation and Connection.
  A request for less work takes priority over a blocker in the same
  message. Every required check and permission still applies.
- A blocker such as “failed” invites Mobilization and Conservation.
  Asking for “more detail” invites Connection and Mobilization.
- A blocked file read or shell command can invite Conservation. A
  successful one can invite Connection. The usual contact and budget
  limits apply. The invitation carries no file or command output.

These cues adjust only current bids. A request to slow down halves
Mobilization's score. A blocker in the request halves Connection's, and
a request for more detail halves Conservation's. A blocked check halves
both other scores relative to Conservation. A successful check restores
full weight for everyone. Each cue replaces the previous one. The weights
expire with the turn. Each part can keep a private record of what it
checked, which response helped and where the evidence came from.

To hear the group, focus an alliance. A member that had no place in the
first round joins a later one under the same budget. Every member has to
propose the same wording. For a direct answer, address a member.

[Stephen Porges's account](https://pmc.ncbi.nlm.nih.gov/articles/PMC9216697/)
inspired the three roles. An [independent assessment](https://pmc.ncbi.nlm.nih.gov/articles/PMC12937499/)
disputes central physiological and evolutionary claims. Kuru uses this
as a metaphor for the current work. It receives no physiological signal
and draws no conclusions about your nervous system from your writing.

## Freudian {#freudian}

<!-- kuru-provider-follow -->

```sh
kuru --mode freudian
```

An open triangle represents competing demands. Any corner can speak, ask a
question of either other corner or check a claim directly.

| Part      | Role     | Tendency                                                              |
| --------- | -------- | --------------------------------------------------------------------- |
| Desire    | id       | Generate possibilities and direct expressions of what would be useful |
| Reality   | ego      | Test proposals against evidence and practical constraints             |
| Standards | superego | Make values, commitments, and quality expectations explicit           |

### How the three parties reach a compromise

Imagine a migration has failed halfway through. You've promised to ship
today. Desire asks which part of the release you can still deliver.
Reality asks what a rollback would overwrite. Standards asks who would
bear the cost of losing new writes.

Kuru asks all three on an ordinary decision. Address a particular part
and it can check its own evidence before it answers. On an open question,
the strongest current bid can change as evidence comes in. Reality can
negotiate, and Standards can warn of a broken commitment. Both have the
same permissions as Desire.

When two parts take opposing positions, a polarization can keep the
disagreement open in this session. Its members share one request for work
or advice between them per turn. Every part can still check a file itself,
subject to the usual permissions. One member finding a copy of the data
doesn't settle the decision for the other.

A recorded compromise needs the same three terms from each member.

| Term             | Example                                                 |
| ---------------- | ------------------------------------------------------- |
| Aim to preserve  | Ship the read-only part today.                          |
| Limit to respect | Leave the new writes intact until the copy is verified. |
| Open question    | Who will check the restored records?                    |

A different proposal leaves the disagreement open. Revisit it when new
evidence matters. Each part keeps its own notes about the wish, fact or
commitment that shaped its bid. Private evidence can prompt a question
without being shared. To hear an alliance speak, focus it and let the
members propose a common reply. A compromise alone gives no public voice.

[Freud's _The Ego and the Id_](https://www.gutenberg.org/files/79682/79682-h/79682-h.htm)
inspired this distinction between impulses, external conditions and
internal demands. Its account of unconscious conflict is a disputed
historical theory. Kuru cannot infer your motives. You decide which
commitments apply.

## Jungian {#jungian}

<!-- kuru-provider-follow -->

```sh
kuru --mode jungian
```

The rosette brings two contrasting views together. A proposal that
combines them still needs a practical test.

| Part       | Role                   | Tendency                                                            |
| ---------- | ---------------------- | ------------------------------------------------------------------- |
| Continuity | ego                    | Track commitments and the current working identity                  |
| Interface  | persona                | Attend to how the work is communicated and received                 |
| Shadow     | shadow                 | Explore neglected assumptions and avoided tradeoffs                 |
| Bridge     | anima_animus           | Connect contrasting perspectives without assigning traits by gender |
| Collective | collective_unconscious | Work with recurring motifs and available project knowledge          |

### Testing a third option

Imagine a migration has stalled. Continuity starts with the promise to ship
today. Shadow asks whether rolling back would destroy new writes. These
two take the first turn together. Address one part directly to hear it
alone. Focus and time spent waiting help decide which two go first next
time. The strongest current bid can change the speaker as the facts change.

Bridge can offer another option. Could you release the unaffected path
behind an existing flag? Collective can look for a similar incident in
the project and name its source. Either can join through a permitted
request. When no individual has focus, a fresh bid of 0.5 or more by a
member of a polarization can bring the other side back into the discussion.

An analogy can suggest the question. Check the current flag before relying
on the answer. To settle a polarization in this session, its members need
to agree on the same proposal and how to test it. One member has to propose
the test, check a permitted file or run a permitted command, receive a
successful result and confirm the proposal. If the check fails, the
disagreement remains open. A successful read shows that the file was
read. Someone still needs to judge what it proves.

Interface can explain a shared finding to the team while the underlying
notes stay private. Each part keeps its own account. A dream may suggest
a recurring pattern as a hypothesis. A current alliance can speak when
its members separately support the same contribution. Neither an image
nor a role grants access to another part's history or another project.

The International Association for Analytical Psychology describes
[persona](https://iaap.org/jung-analytical-psychology/short-articles-on-analytical-psychology/persona-2/),
[shadow](https://iaap.org/jung-analytical-psychology/short-articles-on-analytical-psychology/the-shadow/)
and [symbol formation](https://iaap.org/jung-analytical-psychology/short-articles-on-analytical-psychology/symbol-2/).
A universal collective unconscious and sex-linked archetypes are disputed.
Kuru treats Bridge as a non-gendered role and limits Collective to
attributable material it can access in the project. It cannot infer an
inherited trait or tell you what you've repressed.

## Transactional Analysis {#transactional}

<!-- kuru-provider-follow -->

```sh
kuru --mode transactional
```

| Part        | Role   | Question it can answer                                  |
| ----------- | ------ | ------------------------------------------------------- |
| Inheritance | parent | Which rule applies, who set it and what did it protect? |
| Inquiry     | adult  | What can we verify now?                                 |
| Spark       | child  | What would we like to try instead?                      |

### When the reply answers a different question

Suppose you need to decide whether to undo a migration. Inheritance asks
Inquiry, “Did the test restore succeed?” A reply of “We always take
backups” states a rule. The question about evidence is still open.
Inheritance can request one more try. If Inquiry then reports a successful
restore, the answer can explain what that test established and which new
writes may still be at risk. If the check stays open, ask for the missing
evidence before relying on the backup.

Kuru starts with up to two peers, normally Inheritance and Inquiry.
Asking for another way can bring in Spark. Address one peer directly for
a single answer. Any part can ask a question or use a permitted tool.
The pair retain what was asked, what kind of reply arrived and whether
the question was resolved. A new answer can change who has the strongest
current bid. Inquiry has no automatic priority.

This cast always has three members. A dream can summarize private evidence
or [condense notes](./memory#dream-digests) without changing membership.
The [Eric Berne archive](https://ericberne.com/transactional-analysis/)
describes complementary and crossed transactions. Kuru applies the idea
to observable exchanges among peers. Parent, Adult and Child imply no
age, rank or competence. The mode cannot classify you or infer a hidden
motive.

## Dialogical Self {#dialogical}

<!-- kuru-provider-follow -->

```sh
kuru --mode dialogical
```

| Part        | Role           | Starting position                           |
| ----------- | -------------- | ------------------------------------------- |
| Maker       | participant    | Doing the work now and choosing a next step |
| Successor   | future_reader  | Returning later to maintain or undo it      |
| Counterpart | other_position | Considering someone affected by the choice  |
| Witness     | meta_position  | Comparing views and inviting a missing one  |

### Who could take over the migration?

Maker might suggest keeping a checklist. Successor asks for the rollback
procedure. If they form an alliance and both offer the same proposal on
this turn, the alliance can speak for them. They remain free to disagree
next time. If disagreement continues, Witness or a quieter part can offer
another view. No position sees every private history or decides for the
others. This Witness has a separate identity and history from the IFS
Witness.

Kuru invites at most two positions at first, usually Maker and Successor.
You can address a quiet position directly. A fresh message, an active
relationship or time spent waiting can also bring it back. The strongest
current bid wins. A frequent speaker gets no credit for an old bid.

### When a position persists

A lasting position needs two speakers to quote the same short proposal in
public replies to different requests. For example, Maker might write
`I propose “make it easy to hand off” by listing each migration step.`
Later Successor might reply
`I can test “make it easy to hand off” only if the procedure includes a rollback.`
The phrase inside the double quotes must match exactly. Straight double
quotes also work. The repeated wording is evidence of a recurring idea.
It does not require agreement.

Run `/dream` in the original session while both examples are among the
latest 16 public records. A part can then propose a new participant, perhaps
named Handover. The [dream record](./memory#dream-review) identifies the
original speakers and replies separately from the suggested name. The
new participant can see the attributed proposal subject to current access.
The sources keep their own notes. Use `/undo-dream` to reverse the change.
A temporary coalition alone never adds a member.

[Hubert Hermans’s description](https://www.huberthermans.org/developed-concepts)
and [his account of positions and coalitions](https://www.quadernsdepsicologia.cat/article/download/v22-n2-hermans/1641-pdf-en)
inspire this interpretation. Kuru supplies the four starting positions.
Counterpart can attribute a person’s words and distinguish a possible
response from what they said. It cannot impersonate that person.

## What changes over time

These tables describe the starting membership. Where roster changes are permitted, [dreaming](./sessions#dreaming) can add or retire members while retaining at least one active part for each role. [Relationships](./memory#relationships) can bring two to four parts together as a temporary speaking identity with its own history.

Kuru uses psychological frameworks as software interpretations. Roles influence the work; their modeled states do not establish sentience, diagnose a person, or provide clinical treatment.

# Parts, relationships & memory

Kuru's persistent unit is a part. A part has a stable identity, a role, and its own history. It can send a message directly to another active peer; there is no model that supervises every other model call.

The runtime schedules those calls and enforces limits on rounds, tools, and concurrency. The provider performs inference. This keeps the structure of the pool separate from the model you choose.

## Memory has boundaries

| Scope               | What it holds                     | Who receives it                              |
| ------------------- | --------------------------------- | -------------------------------------------- |
| Shared conversation | Your prompts and public responses | Actors given that session context            |
| Part memory         | A part's private history          | That part                                    |
| Relationship memory | The history of a particular group | That relationship and its authorized members |

If Kuru cannot open a store, [look up the memory symptom](../guide/troubleshooting#project-memory)
before changing any files.

Joining a relationship does not merge the members' private memories. One part's private history is not silently concatenated into another part's prompt.

You can inspect identities with `/parts` and their stored conversation history
with `/memory NAME_OR_ID`. `/notes NAME_OR_ID` and `kuru memory notes ID` read
the separate durable notes namespace. The notes view returns chronological newest
notes plus its requested limit and `truncated` flag, so it does not imply a full
export. The human user can inspect private memory; the separation governs what
the actors receive.

## Search retained words

Use `/search design decision` while idle. Select a hit with ↑ or ↓ and
press Enter to open the source. Use ← to return, → and ← to change pages,
and Esc to close. This private view leaves the conversation and prompt
history alone. Ctrl+F still searches only the current transcript.

The same search runs locally on the command line without a provider.

```sh
kuru memory search "design decision"
kuru memory search --owner ID --session SESSION --kind note "release date"
kuru memory search --tools --order oldest --limit 5 "binary missing"
kuru memory search --tools --order oldest --cursor NEXT "binary missing"
kuru memory search --open SOURCE
kuru memory --personal search --kind profile "short examples"
```

Use an exact identity or session ID, or search all retained records in
this project. Select a kind with `--kind`. Project kinds include
`message`, `note`, `episode`, `digest`, `summary` and `report`. Only
`--tools` or `--kind tool` includes tool results. Search leaves out
reasoning, tool arguments, images, provider state and candidate branches.
For personal notes and current `profile` entries, use `--personal`
separately. Pending suggestions stay out. These searches exclude parent
directories.

Search accepts 1–512 bytes and up to 16 distinct words. It lowercases
Unicode, keeps punctuation and matches each word anywhere in the text.
Exact phrases rank first, then more occurrences, then newer records.
Choose `--order newest` or `--order oldest` for sequence order. Without
an owner filter, copies of the same spoken line across streams in a
session appear once.

The JSON response gives an excerpt, owner, available session and mode,
and a `source` token. Use `--open` in the same store to check and read up
to 8 KiB of that source. Use the `next` token as `--cursor` with the same
terms, order and filters. Pages hold up to 64 KiB and default to 10 hits.
Set `--limit` from 1 to 50. Search checks older records too and keeps the
best 1,024 matches. Narrow the query if `truncated` is true. A new query
includes later appends. If earlier results have changed, search again.

During a turn a part can call `memory_search` where it can record a
note. Its mode limits the search to its own current-session history,
eligible public conversation and its permitted notes, summaries and
consolidated records. A part may explicitly look up an unattended note.
Personal recall requires your project choice, a permitted recipient and
the mode's grant. The private answer goes to the requesting part as
untrusted data. The part may refer to it in a reply. Review
[tool hooks](../reference/hooks) before enabling them.

The owner searches the current records without a separate index. Forget
changes later results, and purge removes the selected store. Neither
changes an earlier export or backup. A shell may save command lines
in its own history.

## Episodes

A successful dream can leave a part a summary of what happened and what
remains unresolved. With new settled history, the summary becomes an
episode. Select it in `/notes ID` to see the private rows it covers.
`kuru memory notes ID` gives the source session and turns, owner, mode,
recording time and dream under `derived`. Older summaries keep their original
text. A first summary without a known source stays a plain dream note.

Each episode picks up after the previous one for that owner and session.
A blank reply or a rejected dream leaves the interval available. Kuru
keeps the original messages. The summaries used to fit a long conversation
into the model's context are separate.

For earlier notes, copy the `next` value into
`kuru memory notes ID --cursor TOKEN`. The page stays on the first revision,
even after new writes. The personal form is
`kuru memory --personal notes ID --cursor TOKEN`.

Undoing a membership change keeps the summary. To remove an episode, use
the same forget control as for another note. Earlier revisions retain it,
and another dream cannot reuse the removed episode's interval.

## Dream digests

A mode can ask a part to condense its own older notes and episodes
when the collection grows or the part records a particular observation.
This optional pass uses one extra request with only the selected records
as memory. The digest appears when the dream is accepted.

In `/notes ID`, a digest lists its sources by number. A later digest can
summarize an earlier one, so the panel also lists earlier sources. All
originals stay readable. The mode decides whether a digest stands in for
the covered wording in ordinary recall. New wording after a correction
is eligible again. Normal visibility and context limits still apply.

Undoing membership changes keeps the digest. To remove it, select it in
the notes panel, press **f** and confirm with **F2**. Any surviving
digest that may still reflect it appears in the receipt. A source becomes
eligible for recall again when no remaining digest stands in for it.

## State timelines

Select a part in `/parts` or a relationship in `/relationships` and press **t**.
Each row shows the state that identity reported about itself, when it was
recorded and the session and turn or operation it came from. Use → for older
rows, ← to return and Esc to close. These records stay in this project.
They never appear in the public conversation or activity feed.

`kuru memory timeline ID --limit 10` lists the newest reports first. Pass
the returned `next` value to `--cursor` for the next page from the same
revision. To remove a report, use `kuru memory forget ID --report SEQUENCE`
with its sequence number. Removing the latest restores the preceding state
or clears the current state when no report remains. Earlier revisions still
contain the original. Older installations can have a last known state with
no timeline entries until that identity reports again.

## Relationships

Open `/relationships` or press Tab from `/parts`. Each entry lists its
members and whether it is live. Press **a** for activity, **h** for
history or **n** for notes. Use → to continue to older records, ← to
return to the list and Esc to close. Each history or notes page continues
from the same revision. Reopen to see later writes.

In the reference frameworks two to four unique active parts can form
a **protection**, **polarization**, or **alliance** relationship.
Other modes can define kinds and group sizes of their own. Parts may propose these relationships during a turn. You can also activate one explicitly:

```text
/parts
/relate alliance FIRST_ID,SECOND_ID
```

Use IDs from `/parts`. A relationship has an identity derived from its kind and membership, independent of member ordering. Its history survives after it stops speaking.

Use `/focus NAME_OR_ID` to focus a part or relationship and `/focus auto` to release it. An ID helps when names are ambiguous. The [framework](./frameworks#who-speaks) decides which groups can speak and how focus affects the choice. In IFS an alliance needs current support from every member.

When a mode gives a group its own character, Activity shows the degree
each member contributes to one outward voice. A recorded conflict can stay
open after the group stops speaking. Its mode decides whether progress
carries into another session and which endings are available.

New relationship activity records who proposed each formation or
activation, the session and the turn when one exists. An explicit
selection outside a turn has no turn attached. Kuru keeps older gaps
visible when it has no record of a formation.

History and notes are separate. History identifies private work without
revealing its text. A plain reply can show its wording when it matches
a confirmed public answer by that relationship in the same session.
Ordinary notes and dream summaries remain readable when the relationship
stops speaking.

## Project scope

Each [local user](./data-privacy#local-user-profiles) has independent
history, project stores and personal memory. Histories persist across
sessions within their project and framework scope.
Opening the same directory through a symlink uses the same project. The
memory service groups confirmed linked Git worktrees with their main
checkout. A subdirectory maps to the same relative path there, even if it
exists on only one branch. A bare repository serves as its own project root.
Separate clones and submodules keep their own memory. File permissions stay
with each session's workspace.

Kuru checks both sides of a worktree link without running Git. If the
repository does not confirm the checkout, Kuru warns you before using an
independent store. Memory commands name the project directory on standard
error. Removing a worktree leaves the project's history intact. Running
`kuru memory purge --yes` in a linked worktree removes the whole project's
memory across all its worktrees.

Changing frameworks selects a different topology. It does not give the new pool unrestricted access to other identities' private histories. Jungian Collective memory is also project-scoped.

### Personal identity

The private `personal/identity.json` file identifies a separate local
database at `personal/<identity digest>/store`. It holds durable notes and
named records. Project conversations and private histories stay in their
original projects. Changing your provider login leaves this local identity
alone.

Your first interactive session asks **Personal memory here?** Keep typing
to leave it off, or answer with `/personal on` or `/personal off`. The answer
also applies to linked Git worktrees. A child directory gets a separate
choice, independent of `/parents`. Check `/status` or type `/personal` while
idle to review it. Turning it off keeps the records.

Enabling also approves the recipient shown in full with the question.
For a new account or endpoint, type `/personal`, check the recipient, then
use `/personal approve`. Widen the terminal if needed. Approval for project
history leaves personal records withheld until you approve sharing them.
Restoring the personal database requires a fresh choice to enable it in
each project.

Kuru saves the answer privately. Project configuration cannot give it.
Local runs without a terminal use the answer in their selected data directory.
With none recorded, they leave personal memory off and the next interactive
launch asks. An outside client sending an A2A request cannot use a local
session's permission.

The mode decides which durable notes and named stores follow you.
Built-in modes keep their notes and stores in each project.
Enabling personal memory leaves existing records where they are. A part
can read up to 16 recent personal records per location it has permission
to use. Each personal write must explicitly select personal memory. Kuru
omits personal arguments and accompanying text from tool calls in that
actor’s project history, including any note arguments in the same reply.

A part with personal notes keeps its dream summaries there too. When
personal memory is off, Kuru skips those summaries. A dream that changes
both stores takes effect together. Review marks these dreams. You can
reject one after signing out if personal memory is still enabled here. Undo
reverses the project's membership or stage changes and keeps personal
summaries. After an interruption, reopen the original project with the
same data directory so Kuru can verify both stores.

Acceptance keeps independent personal notes added since review began.
A conflicting edit leaves the candidate open. If a rejection stopped
after the personal draft was discarded, check the outcome in `/dreams`
and choose **Reject** again for the same open project candidate.
For an incomplete dream, `kuru memory candidate-abandon` also discards
its linked personal draft. Keep the original personal store enabled
until Kuru confirms the result.

Kuru checks your choices again before sending more personal context,
including retries. Turning personal memory off leaves earlier replies
in the conversation. Kuru keeps personal dream summaries out of project
conversation history. When a part reads or compresses earlier `remember`,
`remember_profile` or `revise_note` calls, Kuru withholds the arguments
and accompanying text.

### Personal profile

Keep facts, preferences and standing requests in one place across your
enabled projects. The profile belongs to your personal identity. A part
keeps its own interpretations in its notes.

```sh
kuru memory --personal profile add --kind preference --text "Prefer short examples"
kuru memory --personal profile list
kuru memory --personal profile correct 42 --kind request --text "Use metric units"
kuru memory --personal profile forget 42
```

Choose `fact`, `preference` or `request`. To keep wording out of shell
history and process listings, omit `--text` and pipe up to 4096 bytes of
nonblank UTF-8. You can add your first entry before enabling sharing.
Only this explicit addition can create a personal store from the command
line. It grants no project access.

Use the `sequence` from your list in place of `42`. The list returns
20 entries by default, newest first. Select 1 through 50 with `--limit`.
Pass `next` as `--cursor TOKEN` for the next page. A correction keeps
the original author and names you as editor. Forget removes a current
entry or discards a suggestion. Earlier versions can survive in history,
exports and backups.

In [IFS](./frameworks#ifs), [Polyvagal](./frameworks#polyvagal),
[Freudian](./frameworks#freudian), [Jungian](./frameworks#jungian),
[Transactional Analysis](./frameworks#transactional) and
[Dialogical Self](./frameworks#dialogical),
each active part can use entries you've confirmed and suggest additions
or corrections. Each project needs its own sharing choice and an approved
recipient. You decide what to publish in these modes. Pending suggestions
stay out of requests.

Each mode chooses its readers and writers. Omit `memory.profile` in
a custom mode to grant neither permission. A reader can receive up to
16 recent eligible entries. A direct writer can add without asking.
Parts cannot replace an entry themselves.

To review a suggestion or confirm a direct addition, open
`/personal profile` in the enabled project where it originated. Use ↑
and ↓ to select it, PgUp and PgDn to read, and → for older entries.
Check the source and any wording it would replace. Press **c**, then
**F2** to confirm or **Esc** to cancel. A confirmed entry can reach
eligible readers in all enabled projects. A change to the personal
store or recipient requires fresh review.

Review [tool hooks](../reference/hooks) before granting workspace trust.
Configured hooks can see profile tool arguments and rewrite them.
Project history omits those arguments, free-form hook denial reasons
and post-tool annotations for this call. Personal export includes
current entries and pending suggestions.

### Personal store controls

`kuru memory --personal` works even when signed out. It selects the personal
store for your data directory and leaves all projects alone.

```sh
kuru memory --personal status
kuru memory --personal history --limit 5
kuru --mode ifs memory --personal notes ID
kuru memory --personal notes store/NAME
kuru memory --personal forget ID --note SEQUENCE
kuru memory --personal export --output /private/personal.json
kuru memory --personal backup /private/backups/person
kuru memory --personal verify /private/backups/person
```

Use an exact part or relationship ID, or `store/NAME` for a named store.
The default mode is `ifs`. Notes appear newest first. To forget one,
use its `id.sequence` and the same mode and address. Earlier revisions
can still contain that record. Export saves the active snapshot. Backup
includes history. Keep both outside the private `personal` folder.
Choose a new backup name in an existing folder private to your account.

Close all clients using personal memory before running
`kuru memory --personal purge --yes`. This removes the personal store
and its managed history across projects. It keeps the identity marker,
project stores, exports and backups. Repeat the command to finish an
interrupted purge.

With the same marker and no active store, run
`kuru memory --personal restore /private/backups/person` to recover a
backup. You can move your private data directory. You cannot remap a
personal image to another person or project. Keep the marker safe
because the image alone cannot replace it.

Keep the whole `personal` folder together in an offline backup. Project
backups and project purges exclude it. If Kuru reports a missing or
inconsistent marker, preserve the folder and restore a matching copy
while Kuru is stopped.

### Parent directories

Run `kuru memory parents` or type `/parents` while idle. Kuru checks existing
stores in the same data directory, nearest first, and tells you which
directories it could read. Linked worktrees use the parents of the matching
project directory in the main checkout.

In a child directory, a part or relationship can use its own notes and
summaries from the same mode in a parent. It can also use shared stores
declared in both places if the mode lets it read them. A personal location
never falls back to a parent's project records. Classified notes, carried
records, waiting messages, transcripts, private histories, reports,
membership and preferences stay where they were written.
Each inherited record names its directory. When space is short, Kuru keeps
local context first and then favors nearer parents.

After a check, `/status` shows how many parents are in use. Run `/parents`
to review the destination and directory names. For example, if the first
parent needs confirmation, `/parents approve 1` lets the displayed ChatGPT
account or Responses endpoint receive that parent's eligible records.
Other children can reuse this choice for the same destination. The offline
demo needs no confirmation. A headless run leaves out unconfirmed parents
and tells you on standard error.

Kuru releases each parent before making provider requests and checks again
on the next turn. An unreadable or changing parent is left out with a reason.
New project records, dreams and undo stay in the project you opened.

Use `kuru memory parents stop` or `/parents stop` to stop looking above the
current directory. The limit also applies to projects below it. For example,
a stop at `work` lets `work/app` see memory in `work` and excludes everything
above `work`. This works even when `work` has no memory. Use `allow` in the
same directory to lift its limit.

Only your private settings control these limits. An unreadable setting
stops discovery and shows a warning. Checking a parent leaves its data
unchanged. To upgrade or change that memory, open the parent itself.
Forgetting, purging, exporting and backing up a project leave out its parents.

### Earlier worktree stores

Kuru tells you once if a linked checkout already has its own memory.
Conversations use shared project memory. The earlier data and revisions
stay separate.

Inside the original worktree, use `.` to select the earlier store. For
another worktree, use an absolute directory or a path below `-C`. Kuru
refuses parent components (`..`).

```sh
kuru memory --separate-store . status
kuru memory --separate-store . history
kuru sessions --separate-store .
kuru sessions --separate-store . export SESSION_ID --output conversation.md
kuru memory --separate-store . export --output earlier.json
kuru memory --separate-store . backup /private/backups/earlier
kuru memory verify /private/backups/earlier
```

These commands leave the original schema in place. The catalog includes
removed sessions. To continue that history, [restore the verified
backup](#migration-and-backups) into a fresh project with `--remap-project`.
Kuru cannot merge two stores.

To remove **only the earlier store**, use
`kuru memory --separate-store . purge --yes`. Without the selector, purge
removes the shared project's memory. Finish any inspection or backup
before moving or deleting the linked checkout.

## Local storage

Commands open on the same project can share its private memory service.
When the last client disconnects, the service finishes any work it already
accepted and shuts down with its Dolt engine. A later command can reopen the
project and use the saved sessions.

If the command that started the service exits before connecting, the
service still finishes work for any other clients. As soon as it has no
clients or outstanding work, it closes.

Kuru stores durable state in a separate Dolt database for each project:

```text
$XDG_DATA_HOME/kuru/memory/<canonical-project-hash>/
```

If `XDG_DATA_HOME` is unset, the data directory is `~/.local/share/kuru` on macOS/Linux or `$env:LOCALAPPDATA\kuru` on Windows, with `$env:USERPROFILE\AppData\Local\kuru` as its Windows fallback. `--data-dir` or `KURU_DATA_DIR` chooses a separate directory. Workspace file tools exclude the data directory. Restrict access as you would any chat history.

Kuru includes its verified native Dolt engine and license notices in the
executable. First memory use extracts them locally, including when offline, and
runs the new engine once to confirm its exact version before using it. Later
runs read the complete cached payloads for their pinned digests, revalidate their
checked names and identities and reuse the cache at `tools/dolt` inside the data
directory without running the engine again for a version check. An intact cached
engine that cannot run on this system is reported when its database fails to
start. Independent warm opens verify concurrently;
the installation lock is reserved for missing-cache extraction and publication.
No separate engine installation or runtime download is needed. `memory.cache_dir`
selects another extraction directory. Corrupt existing caches fail before
execution and remain preserved.

While memory opens, Kuru shows one plain sentence about what it is doing, such as
"Opening this project's memory…", "Getting Kuru's memory ready on this computer…"
on first use, "Creating this project's memory…" for a new project, "Upgrading
this project's memory…" after an update, or "Waiting for another copy of Kuru to
finish with this project's memory…" while another copy of Kuru still holds it.
On a terminal the sentence is rewritten in place and erased when memory is
ready; when standard error is not a terminal, each new sentence is written once
on its own line. An interactive session whose standard error is redirected but
whose standard output is a terminal shows the sentence on that terminal instead,
rewritten in place and erased before the interface opens. It is not a timer or
proof that a step succeeded. Command output, including JSON, remains on standard
output and never receives the sentence.

The first conversation/runtime command (`kuru run`, `kuru dream`, `kuru
undo-dream`, the TUI, or `kuru serve`) that opens a writable project store also
shows one short local storage notice per project after the store is actually
ready. It names the escaped managed directory and points to `kuru memory --help`,
which lists the controls: `kuru memory notes ID`, `kuru memory export
--format json --output PATH`, `kuru memory forget ID --note SEQUENCE`, and
`kuru memory purge --help`. Headless commands write it to stderr; the terminal
interface shows it in the status line until your first key or paste, never as a
conversation entry, and `/status` always shows the directory. Kuru records that
the notice was shown only after stderr or the first TUI frame completes. It is
not provider input or peer chat.
Memory and chat do not expire automatically; selected-note forgetting changes
current memory while retaining earlier Dolt revisions.

The authenticated SQL sidecar runs only while its owning Kuru process needs it. Existing SQLite data is imported from a consistent snapshot; the original and snapshot remain preserved.

Messages can contain ordered text and structured tool-call/result blocks. Schema
3 labels old rows as literal text and new typed rows with an explicit content
format; JSON-looking old messages remain text. Schema 4 retains compact indexed
operation receipts across later writes, while preserving old candidate branches
on their historical schema. Older Kuru binaries that do not support schema 4
refuse the upgraded store instead of downgrading it.

Schema 5 retains physical session identity on new transcript and actor-history
rows while leaving ambiguous legacy rows unattributed. It also adds strict
context-summary and cursor records for bounded same-view compaction. Existing
session-scoped admission permits different conversations to run together while
keeping one driver per session. Policy-selected continuity admits bounded
same-actor current summaries from other sessions through own-history visibility,
while keeping the current session's cursor and raw suffix separate. Older shared
summaries are omitted whole when needed for model fit; foreign raw rows and
producer-private reasoning sidecars are never projected. Older binaries refuse
schema 5 rather than assigning or dropping session provenance.

JSON and Markdown memory exports use export format version 3 and include each
message's optional session identity and content-format discriminator, plus
strict context-summary and cursor records. Unattributed legacy rows retain a
null session identity. Export consumers should check those versions before
interpreting the stored content.

### Saved reasoning

On the two OpenAI routes, a part can continue its work after you close
and reopen a session. When the provider supplies encrypted reasoning in a
successful draft, consultation or reply, Kuru attaches it to that part's
private history. Kuru never decrypts or displays it.

Only the same part in the same session can reuse those items. The model,
endpoint and subscription login or API key must still match. Your mode must
allow the part's own history. Compaction stops earlier items from being
sent and keeps the originals stored. Kuru reports whole groups it had to
skip for space, missing companion data or a provider refusal. A different
model or account and deliberately redacted replies are outside that count.
If the provider explicitly declines
saved reasoning before producing output, Kuru displays a notice and tries
the request once without it.

The items stay out of other parts' prompts, forks, search, session exports
and memory exports. Project backups preserve them. Purging the project removes
them with its store.

Use `kuru memory status` to inspect the store and current revision, `kuru memory
history` to list committed changes, or `kuru memory notes ID --limit N` to read
one identity's current-mode notes from an existing live store. Exact retained
part and relationship IDs remain readable after inactivity; names and roles use
active identity resolution. Notes limits are 1–1000, defaulting to 100. Dream
candidates stay private until promotion. Undo adds a compensating revision and
preserves later conversations.

### Dream review

Open `/dreams` to see the current mode's published changes, refused proposals
and summary counts. Tab lists retained candidates. Select one and press
Enter to check the exact branch, base and head. Reading the history leaves
private instructions, summary text and provider errors out of the panel.

In [Dialogical Self](./frameworks#dialogical) and other modes that require
two public examples, use `/dream` in the session
where they occurred. A **Public position** entry shows the suggested name
and the two original speakers and reply references. The speakers quoted
the same proposal on different requests. They can still disagree about it.
The new position receives the shared excerpt with its sources, subject to
current access. Each source keeps its own private notes. Undo archives the
position, and `/units restore ID` brings back its original identity.

For example, two replies might both quote “prepare the handoff” while
answering different requests. The proposer can suggest a short name such
as Handover. If either reply leaves the 16 most recent records before
acceptance, you can reject the old candidate and use `/dream` after two
fresh examples.

Each new validated dream report records the session and the private revision it
followed. Kuru checks the report against that candidate's own history. An
earlier dream inherited by a new branch cannot prove the new dream finished.
Reading a report leaves live memory and the candidate unchanged.

Acceptance publishes one validated dream, subject to a fresh check of its
membership, developmental changes and private revision. Rejection discards
that whole candidate, including its summaries. You can still reject a
verified candidate after another dream or undo changes the live stages or
learned values. Kuru checks the original values for rejection and the
current values for acceptance. An incomplete or uncertain
candidate stays outside both actions. A change to live history may still
allow acceptance if the two revisions can be reconciled. If a reply is
lost, open `/dreams` and press F2 to check its original outcome. Changes stay
blocked until that check succeeds. A missing branch alone proves no outcome.

A mode can declare how a recorded observation changes the roster or a
speaking threshold. The report shows the cause and the earlier and new
values. If a step no longer fits, **roster conflict** identifies its track
by number in the mode declaration. That track stays at its earlier step.
Other tracks, learned values and summaries can still take effect. A fresh
finding counts once on publication, even if the step was refused. The part
can report the same code again later.
The shipped modes leave these changes off by default.

Undo restores membership, stages and learned values from the latest changing
dream. Added parts remain archived with their records. A later change to a
part stays in effect. Later conversations,
modeled reports, promoted summaries, episodes and digests stay in memory.
See the [review controls](../reference/commands) before confirming.

### Note changes

Notes output includes a stable sequence and stored role for each current row.
When a mode classifies a project note, the terminal also shows its kind and
owner. The command line includes `origin` with any creation facts the mode
uses. The built-in modes continue to use ordinary notes.

A mode can change which notes their owner recalls and how much weight each
gets. For example, a mode might recall a note when the same condition returns.
You can still read the original even when the owner cannot. Editing retains
the classification. Forgetting removes the current note and origin together.

A mode can link different accounts of one event or person without sharing
private notes. The panel shows only the selected owner's account. A peer
can also deliberately offer wording for another peer to carry. The original
author remains visible through a handoff. If required, both holder and
author need current consent from the recipient. Releasing ends recall and leaves
the holder active.

When a mode asks a message to wait, delivery requires both the recorded
condition and current permissions. It happens on an eligible request by
the recipient. No extra model call runs to check for mail. A `transfer`
row shows the status and shared wording. Its wording cannot be edited.
`queued` means ordinary dispatch when the route is open. `delivered`
confirms that a waiting message reached the recipient’s history.
Forgetting a waiting copy cancels delivery. A message already received
stays in that conversation.
Elapsed time alone never removes a note.

Use `kuru memory edit ID --note SEQUENCE --text TEXT` to correct one note.
The receipt identifies the mode, owner and sequence. Earlier wording stays
in history, and summaries, other dream notes and conversations remain
unchanged and may still reflect it. By default the owning part reads the
new wording without a notice. A mode can request a private notice of a
correction. `kuru memory edits ID --note SEQUENCE` shows the editor, earlier
text and revision of each recent change. Confirming a revert that replaces a
live note's wording counts as a human edit. Keeping a note or restoring a
forgotten one adds no edit.

Press Ctrl+N in an idle composer to choose an identity without losing the
draft, or use `/notes ID`. Select a note with ↑ or ↓. Press `e` to edit
and F2 to save, or `f` and F2 to forget. Ctrl+U clears an edit, Enter adds
a newline, and Esc cancels. The replacement can contain up to 8192 UTF-8
bytes. If someone has already changed the wording, reopen the view before
editing again.

`kuru memory forget ID --note SEQUENCE` removes the selected sequence even if
someone changed it since you opened the view. It records a new revision and leaves
conversations, other notes and earlier revisions intact.
It provides no secure erasure.

### Compare and revert notes

Open `/memory-history` while idle. Choose a revision with ↑ or ↓ and press
Enter to compare it with the newest one shown. To compare two specific
revisions, press Space on the first and Enter on the second. Tab switches
to read-only dream candidates. Enter on a changed note or summary traces
its origin. An unknown writer means the store lacks that evidence.

Learned parameters appear separately from development stages. Strength,
threshold and range belong to the part. Capacity belongs to the mode, so
leave out `--owner` when checking it with `kuru memory diff`.

To undo a note change, compare an earlier main revision with the latest.
Select a note for a part in the current mode and press **r** to preview
all affected notes for that part. Space toggles each choice. By default
Kuru restores earlier wording, keeps later notes and leaves forgotten
notes absent. Press Enter to review the counts, then F2 to confirm or Esc
to go back. Esc again closes the panel.

A revert adds a revision. Earlier versions, other parts and later
conversations stay intact. To undo a revert, use the previous revision from
its receipt as the next target and review the choices again. **A forgotten
note returns only if you select it.** If the view is stale, reopen history
and compare again. If the outcome is unclear, inspect history before retrying.

From the CLI, copy full hashes from `kuru memory history`. Run
`kuru memory diff FROM TO`, then `kuru memory blame ID --note N` to
identify a source. Preview with `kuru memory revert ID --to HASH`. Repeat
with `--apply TOKEN` from that preview and your choices for individual
sequences, using `--keep N`, `--forget N` or `--restore N`. Restoring a
classified project note brings back its original kind and creation facts.
Its owner still needs the mode’s permission to recall it.

### Stable message IDs

For programs using `kuru-memory`, a `MessageId` combines the retained project
history, logical stream and signed sequence. For a private note this names
the mode and owner even after a layout move. The same ID can have corrected
text in a later revision. Forget makes it absent from current memory.

The privileged `MemoryStore::lookup_message` and `message_page` calls require
an independently authorized namespace. An optional session filter excludes
unattributed rows. Read older or newer from either end or include a specific
starting message. Each page returns up to 1024 rows and 32 MiB. Pass the
opaque `next` cursor unchanged in the same scope and direction. Pages stay on
the captured revision as the project changes. The `historical` flag signals
that the selected view has advanced. An earlier revision can be inspected
explicitly without bringing forgotten text into a part's context. Restoring
a backup keeps its message IDs and requires a new cursor.

### Project removal

Use `kuru memory purge --yes` only when you intend to remove one project's
managed local Dolt memory and revision history. It also removes recognised
managed recovery copies and suppresses that project's automatic legacy SQLite
re-import. It retains original/shared legacy SQLite inputs and migration
snapshots, exports and backups, other projects, engine cache, and lock objects.
It refuses a live owner, never kills another process, and does not promise secure
erasure or rewrite copies outside the managed project store. After memory is
gone, it removes that project's bounded diagnostics ring. An incomplete purge is
resumed only by rerunning the same explicit command against its recorded
identities.

`kuru memory export` reads every application message, state, context-summary and
context-cursor row from one captured committed `main` revision. The JSON default
and Markdown option preserve the same rows and a manifest with revision, schema
and row counts. The manifest counts excluded native continuations in
`provenance.excluded_native_continuations`. Previous revisions, candidate
branches, uncommitted rows, operations and schema tables are excluded. Export is
provider-free and refuses fresh stores, legacy import, and overwriting an output
path; it is not a history-rewrite, purge, or secure-erasure operation.

The export is full-project data for its invoking owner and can contain
[composer submissions](../reference/commands#recall-project-prompts), including
literal pasted text and custom commands, as well as producer-private state
such as settled provider reasoning summaries. Keep its
output private. Transcript, peer context, fork presentation, and session export
do not project that state. During an active selected-speaker turn, the existing
TUI may show a bounded transient text-only reasoning preview; it carries no
provider coordinates, clears with the turn, and is never a durable record.
The producing part can reuse a linked summary with its saved reasoning.

History follows the Dolt commit graph from the current revision toward older
ancestors, with a stable hash tie-break rather than wall-clock ordering. Kuru
reconciles an interrupted write against its durable receipt before it continues,
so it can distinguish no pending operation, a completed operation, and one that
did not commit. It answers from the receipt as soon as it exists, and otherwise
waits for the interrupted write to finish, within the existing operation
deadline.

Current writable branches retain compact internal operation receipts for exact
lost-reply reconciliation. Historical schema-1-through-4 branches keep their
older receipt shape. Kuru reclaims a dream candidate only after its promotion
or explicit abandonment is durably resolved. Unresolved
candidates, conversations, notes and reachable revisions do not expire
automatically. The bundled engine performs bounded, growth-triggered storage
maintenance while Kuru owns it, but retained history can continue to grow. This
maintenance is not secure erasure. If a private install stage cannot be removed
after the engine is published and verified, Kuru keeps that stage with a receipt
and collects it on a later open; leftover stages are counted, and a sweep that
leaves at least a small cap of them behind is reported to diagnostics. An
installation that stops before publishing, after an error or a cancelled open, is
handled the same way: a stage it cannot remove is receipted as unpublished and
reported to diagnostics, and the receipt and diagnostic name the stage. An error
the installation itself returns names it too; a cancelled open returns none, and
an internal failure such as a crashed worker may not. Kuru records a retained
stage before it releases the installation lock, so another installer never finds
an unrecorded one. A failed activation instead
keeps its stage deliberately as evidence and names it in the error. No stage
whose removal is still uncertain is deleted. If even the receipt cannot be
written, diagnostics say so, as does a notice on standard error when an
inspection command's own open published the engine: Kuru could not remove some
leftover setup files and will not retry, and they have to be removed by hand when
no copy of Kuru is running. That stage is never collected automatically.

An operating-system writer lock prevents two Kuru processes from overwriting the same project's topology. Read-only session listing remains available.

## Seal project memory

Project stores start unsealed by default. To protect an existing project's
history, close its sessions and run the following in that project.

```sh
kuru memory seal
kuru memory seal --yes
kuru doctor
```

The first command shows the removal warning and stops. The second asks for
exclusive access to this project's store, including shared worktrees. Kuru
builds a private replacement, checks the retained revisions and branches and
opens the published store before removing the plaintext original. Keep the
directory together if this stops. If doctor reports incomplete sealing,
preserve both copies and retry `kuru memory seal --yes`. Before publication
Kuru can restore the original. After publication it keeps the sealed store
and verifies it again before finishing cleanup. The predecessor can still
be readable until then. Removal does not guarantee secure erasure.

To start future projects sealed, set `seal_new = true` under `[memory]` in
your user configuration file. This also applies to new stores built from
legacy SQLite input. Ordinary opens, setting changes and software updates
leave existing stores in their original format. Native restores keep the
backup's protection. You can explicitly seal a restored plaintext project.

### Keep the recovery key

Use a private terminal for the first seal in each data directory. Kuru
stores the directory key in the native credential store, reads it back and
shows its recovery form once. Save it outside this directory and any
terminal log. Type `saved` and press Enter to confirm. A cancelled handoff
can be repeated until you confirm. **Losing both the recovery key and the
keychain entry loses access to that memory.** The same key covers later
projects sealed in this directory and their native backups. Purging one
store leaves that key available to the others.

An unattended first seal stops without creating or converting a store,
even with `--yes`. Run an interactive chat with the setting enabled to
create a new sealed project, or run the explicit command in a terminal
for an existing project. Later projects can use the confirmed directory
key unattended. If key storage is unavailable, restore the OS service
before choosing a new seal. Kuru never substitutes a plaintext project.

For an existing sealed store or image, use `--recover-memory` if the
keychain item is missing, inaccessible or on another computer. Kuru
prompts without echo for this operation only. Supply the key saved when
the source was sealed. Never put it in a command, chat or configuration
file. A wrong key leaves the original intact. When access is denied, you
can also unlock or authorize your keychain and retry.

```sh
kuru --recover-memory
kuru --recover-memory memory verify PATH
kuru --recover-memory memory restore PATH --remap-project
```

Restore into an absent target. Omit `--remap-project` for the original
canonical project. Remapping changes project ownership and gives the
store a fresh local instance. Its content still needs the source key,
including when restoring into a different data directory. A private
whole-directory copy taken with all owners stopped can also be restored
intact at the original project path and opened with the saved key. The
prompt does not save a new keychain item. Repeat it whenever needed.

### What stays readable

Kuru encrypts the project's content before sending it to the bundled
database. This includes conversations, private histories, tool and turn
journals, notes, summaries, dream branches, saved prompts, session labels,
part display names and derived text. It applies to the project store under
`memory/<project-hash>/`, its protected stages and native backups made
after sealing. Search runs on opened records in the memory owner without
a plaintext search index. Doctor reads local protection metadata without
opening a closed database or looking up the key. The marker alone cannot
prove the contents are intact.

A copy still reveals identifiers, including project, actor and record
IDs, namespaces, kinds, timestamps, sizes, revision relationships and
key identifiers. Exports are deliberately readable. Earlier backups,
preserved SQLite databases and snapshots, any plaintext copies you kept
and temporary originals awaiting cleanup remain outside this guarantee.
Other project stores, personal memory, sign-in state, diagnostics, file
checkpoints and engine and tool-list caches are separate. Keep the whole
data directory private. Sealing cannot contain another process running
as your user, including an approved shell command, or protect text
displayed on screen or sent to a provider.

## Migration and backups

Close older Kuru sessions before the first launch with Dolt. Kuru imports the current project's rows from `memory.sqlite3`, verifies them, and preserves the original plus a complete snapshot under `memory/legacy/`. Other projects are imported when opened. After migration, older Kuru versions write only to the old SQLite store, so avoid using them with the same data directory.

Run `kuru memory inventory` to see which legacy projects are present. To
import them together, close older clients and run
`kuru memory import --all-projects`. Each project keeps its original identity.
Kuru applies user memory settings and managed policy. It skips workspace
configuration, `--config`, and `-c` overrides. Select another data directory
with `--data-dir` if needed. Use `--source-scope` separately for a moved project.

The command returns JSON. An absent source returns `null`. If the inventory
exceeds its limits, the whole command stops before the first import.
Otherwise, `scopes` contains one result per project and `unresolved_rows`
counts rows that could not be attributed.

| Status           | Meaning                                                                               |
| ---------------- | ------------------------------------------------------------------------------------- |
| `imported`       | The validated receipt gives the row counts, revision and snapshot digest.             |
| `already_active` | The existing project was left alone.                                                  |
| `suppressed`     | A previous purge prevents re-import.                                                  |
| `unresolved`     | Kuru could not verify the destination safely.                                         |
| `refused`        | The listed reason prevented this import. Other projects can proceed.                  |
| `unconfirmed`    | The operation may have taken effect. Check inventory and the project before retrying. |
| `not_attempted`  | An interrupt stopped new imports.                                                     |

Ctrl+C lets the current import settle and sets `interrupted`. The command
exits nonzero on interruption, unresolved rows, a refusal or uncertain work.
Preserve the SQLite file and WAL, review the report, then run the command
again to pick up eligible projects. Active projects are skipped.

Memory-owned directories must be private. On macOS and Linux, Kuru names a
rejected real current-user-owned directory with group or other access and asks
you to restrict that exact path to mode 0700. This includes project data,
managed Dolt cache and version directories, cold probes, installation
destinations, and private server directories, whether or not legacy SQLite is
present. It never changes access modes or offers that remedy for a link or
foreign-owned path. On Windows, correct the project data directory's owner-only
access in native file security settings before retrying; managed runtime and
server directories retain native filesystem diagnostics rather than receiving a
Unix mode instruction. Kuru leaves the rejected directory and its permissions
unchanged; correct that exact path before retrying.

An interrupted import can resume after validation. Partial imports are stopped and preserved under `memory/interrupted/`; a failed import never becomes the active store. Keep the original and snapshots until you have checked every project you want to retain.

New project stores are created by copying a pre-built, schema-only template
instead of running every schema upgrade. The template lives beside the engine
in its cache, under `<engine version>/templates/`, and is built once per
machine, engine and schema. It holds only schema, migration receipts and a
fixed placeholder identity, never project data or credentials, so every
project sharing the cache can use it and `kuru memory purge` leaves it in
place. Each copy takes its own identity and credentials on its first start and
shares only schema history with other copies.

What the first launch pays: the first new project on a machine, and the first
after an update that changes the schema or the engine, builds the template
before copying from it, which takes about as long as building a store directly
did. Every later new project opens faster, because it skips the schema
upgrades. A project that imports older SQLite data, or a configured development
engine (`memory.dolt_binary`), is still built directly. Whichever way a new
project is created, including while the first launch builds the template,
Kuru shows "Creating this project's memory…" until it is ready.

If the template is busy (another Kuru process is building it) or cannot be
used, the new project is simply built directly, with a warning in the memory
service log; you do not need to do anything. If a copy turns out to be damaged
once its own database has started, that open fails with a template error,
nothing appears at the project's path, and the damaged template is moved
aside: opening again builds a fresh template. The unready copy is set aside
under `memory/interrupted/`, at once if its database had started serving and
otherwise when you open the project again, without starting it; a copy
interrupted by a crash is set aside the same way. If the first launch's
template build fails, or copying the project from the template it just built
fails, that open fails with that error and opening again tries again (a copy
that finds the new template damaged also moves it aside); Kuru never runs the
schema steps twice in one open. See
[memory storage](https://github.com/replygirl/kuru/blob/main/docs/memory.md#new-projects-and-the-store-template)
for the details. If Kuru keeps warning that it cannot read a template, delete
that template's directory under `templates/` while Kuru is not running; it is
built again once.

Kuru also applies compatible database schema upgrades automatically when a
writable project opens. Each upgrade is prepared on an internal isolated branch
and is fast-forwarded only after its committed receipt and schema validate.
Interrupted attempts are retained for inspection instead of reset or deleted.
Read-only access reports an older supported schema without changing it; an
unknown or inconsistent schema stops safely. The database schema version is
separate from the format-1 activation record, database identity record and
supervisor protocol format, and older dream candidates remain historical rather
than being rewritten.

Startup also stops if retained migration attempts are ambiguous or exceed its
bounded inventory. It keeps that history and reports the condition for recovery
rather than deleting or resetting branches.

Schema 8 records each published upgrade in the same commit that publishes it.
Later opens check a recorded upgrade branch against its record and `main`'s
history, without checking the branch in full each time. A record that disagrees
with the store stops the open without changing anything. A branch without a
record is still checked in full. The first writable open after updating
upgrades an existing project once: it checks every retained branch in full one
last time, records the ones it accepted, then reopens the upgraded store. Until
that writable open, a read-only command reports
`memory schema version 7 requires writable upgrade to 8` and changes nothing,
just as it does for any pending schema step. Projects created after the update
start at schema 16. Its optional private attachment column is empty for
messages that predate this feature.

Schema 9 adds a version to each project state row. Existing values keep their
exact bytes and start at version zero; every overwrite advances the version,
including equal-value writes and turn checkpoints. Conditional publication
compares all expectations and writes its entire batch in one transaction. A
stale expectation leaves values and revision history unchanged. Dream writes
advance only their candidate's versions until exact promotion. Historical views
keep their schema, and older binaries refuse an upgraded schema they do not
understand. Concurrent conversation admission remains gated.

Schema 10 stores each mode's membership separately from its identity reports.
Membership changes check the version they loaded; ordinary reports replace only
that identity's last report. Focus belongs to the session. Dreams and undo change
membership without replacing current reports or another session's state, and
retired identities remain inspectable.

The upgrade materializes the latest legacy topology and preserves its original
bytes. Malformed input or conflicting split records stops the upgrade without
publishing a partial result. Legacy project-wide focus is left unassigned.
Complete topology reads use a single committed revision, with bounded pages for
larger inventories, so updates during inspection cannot mix old and new records.

Schema 11 lets each new session record its starting directory and workspace
identity. A fork records its own destination. Existing sessions keep their
earlier records and history. Exports and backups can include directory names.
Workspace records grant no permission to run tools.

Schema 12 adds optional origin data for classified notes and transfers. Existing
notes keep their sequence and wording. A full memory export preserves the
origin alongside each classified message.

Schema 13 records turns for attributable private history and sources for
new episodes. Existing rows keep their wording and sequence without any
guessed attribution. Exports and backups retain the new evidence.

Schema 14 stores links between digests and the records they summarize.
Earlier notes keep their original content and sequence.

Schema 15 reserves extra storage for protected session labels. The 1,024-byte
UTF-8 limit stays the same. Existing labels keep their exact text and the
upgrade leaves plaintext projects unsealed.

Use `kuru memory backup PATH` to capture a restorable native image while other
sessions continue writing, and `kuru memory verify PATH` to check it through an
independent native restore. Images retain revision history, candidates, sessions,
private memory and usage, so keep them private. They exclude credentials, trust
grants, live claims, service endpoints and runtime caches.

Large backups can run longer than four hours while work advances. If a
connection drops and the destination exists, use `kuru memory verify PATH`
to check whether the backup was published successfully.

`kuru --data-dir NEW_DIRECTORY memory restore PATH` requires an absent target.
Restoring from another canonical workspace also requires `--remap-project`.
The target receives fresh ownership while retaining its checked history namespace.
Supported historical schemas migrate in a private stage. Dirty main and usage
roots are preserved through appended staged and working snapshots before writable
activation; other refs and the original image remain unchanged. Keep the image
until you have checked restored sessions. Do not copy a live `.dolt` directory or
remove a held lockfile. See the contributor [backup and recovery guide](https://github.com/replygirl/kuru/blob/main/docs/memory.md#backup-and-recovery)
for publication, cancellation and retained-stage behavior.

See [sessions and dreaming](./sessions) for resuming a transcript and changing the pool's membership.

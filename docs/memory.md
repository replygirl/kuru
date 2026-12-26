# Memory storage

Kuru uses full Dolt for local, versioned memory. Each canonical project directory
has a separate database and revision history. Parts and relationships retain their
private namespaces inside that database. The SQL server binds to loopback with
generated local credentials. A private per-project memory service owns Dolt,
allows checked Kuru clients to attach, and stops once no client is attached and
accepted work has settled.

```sh
kuru memory inventory
kuru memory import [--source-scope SCOPE]
kuru memory import --all-projects
kuru memory status
kuru memory history [--limit N]
kuru memory history --revision HASH
kuru memory history --check-wording
kuru memory search [--owner ID] [--session ID] [--kind KIND] [--tools] TEXT
kuru memory search --open SOURCE
kuru memory diff FROM TO [--owner ID] [--limit N]
kuru memory blame ID --note SEQUENCE [--at REVISION]
kuru memory blame ID --summary SUMMARY_ID [--at REVISION]
kuru memory revert ID --to HASH
kuru memory revert ID --to HASH --apply TOKEN [--keep N] [--restore N] [--forget N]
kuru memory candidates --limit 16
kuru memory candidate-status BRANCH
kuru memory candidate-abandon BRANCH --base BASE --head HEAD
kuru memory notes ID --limit 100
kuru memory timeline ID --limit 50 [--cursor NEXT]
kuru memory edit ID --note SEQUENCE --text "Correct wording"
kuru memory edits ID --note SEQUENCE --limit 20
kuru memory forget ID --note SEQUENCE
kuru memory forget ID --report SEQUENCE
kuru memory purge --yes
kuru memory export --format json --output committed-memory.json
kuru memory backup /private/backups/project
kuru memory verify /private/backups/project
kuru --data-dir /private/restored-state memory restore /private/backups/project
```

`kuru memory inventory` reads one bounded, read-only SQLite/WAL snapshot from
the legacy source and reports opaque project scopes, row counts, and whether a
scope is unimported, already imported, suppressed, or unresolved. It does not
open Dolt projects, activate workspace configuration or trust, or print legacy
rows. An unresolved inventory is incomplete evidence; preserve the source and
inspect it rather than treating absent rows as proof that no data exists.

Inventory and exact scope checks continue while SQLite advances through the
source. A 30-second gap in scan progress stops the read. A locked database
can fail sooner. Close older writers and retry after a stall. The inventory
still refuses more than 250,000 rows, 1,024 scopes or a name over 1,024 bytes.
Both checks require ordinary `messages` and `state` tables.

`kuru memory import` explicitly imports the exact current-project scope shown
by inventory. Use `--source-scope SCOPE` only to select a different inventoried
scope for a moved project. Import refuses ambiguous or changed sources,
unsupported state, collisions, an existing or suppressed target, and active or
draining project ownership. These refusals do not activate the target. A
successful import retains the original SQLite database and WAL and a validated
consistent snapshot, and returns a bounded receipt with source and target
scopes, counts, snapshot digest, and resulting revision. SQLite may rebuild its
SHM sidecar while taking a snapshot; SHM bytes are not promised to remain
identical. Imported content and receipts remain private project data.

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

| Status | Meaning |
| --- | --- |
| `imported` | The validated receipt gives the row counts, revision and snapshot digest. |
| `already_active` | The existing project was left alone. |
| `suppressed` | A previous purge prevents re-import. |
| `unresolved` | Kuru could not verify the destination safely. |
| `refused` | The listed reason prevented this import. Other projects can proceed. |
| `unconfirmed` | The operation may have taken effect. Check inventory and the project before retrying. |
| `not_attempted` | An interrupt stopped new imports. |

Ctrl+C lets the current import settle and sets `interrupted`. The command
exits nonzero on interruption, unresolved rows, a refusal or uncertain work.
Preserve the SQLite file and WAL, review the report, then run the command
again to pick up eligible projects. Active projects are skipped.

Status identifies the current project store, branch and revision. History lists
committed memory updates in Dolt graph order, newest first; timestamps do not
decide the order. These commands do not expose database credentials.
`/memory-status` and `/memory-history` provide revision inspection in the TUI.
`/memory NAME_OR_ID` continues to inspect an identity's conversation. `/notes
NAME_OR_ID` reads that identity's separate durable notes. Both use the selected
mode; an exact retained part or relationship ID can be inspected after it is
inactive, while names and roles resolve only among active identities. Notes are
the newest requested messages in chronological order, with `requested_limit`
and `truncated` in the result. `kuru memory notes ID --limit N` accepts N from
1 through 1000 and defaults to 100. It reads an existing current Dolt store and
does not import legacy SQLite data or create memory for a fresh project.

The history field `provenance.source` describes the evidence for a revision.
When it is `mode`, the entry gives the mode and the first 12 hexadecimal
digits of the profile digest. Use the full revision hash to identify the
write. `unrecorded` means no version was recorded, including ordinary
revisions from older releases. Kuru never substitutes the currently selected
mode. `no_mode` identifies known storage operations, including schema
upgrades, imports from preserved SQLite snapshots and merges that bring
live changes into a dream. Each underlying write keeps its own evidence.
Backup and restore retain the recorded evidence, including when the original
store's history moves to a different checked project.

Use `kuru memory history` to list the latest 20 revisions. Set `--limit` to
a number from 1 to 1000 to change the list size. Copy a full hash into
`kuru memory history --revision HASH` or `/memory-history HASH` to see that
revision's recorded operation, version, writers and instruction evidence.
The command accepts revisions reachable from the selected history.

`writes.version` contains the mode, optional author label and both complete
[version digests](architecture.md#mode-versions). `writes.writer` is the
default writer for that revision. `writes.state_writers` gives any exceptions,
keyed by the SHA-256 of each state key. For a part, `instructions` includes
the text if the stored membership at that revision contains one matching ID
and the exact recorded instruction digest. Relationship instructions are
generated on demand. If only the digest is available, the result reports
`unavailable`. This can also happen when an older session writes after a
wording upgrade.

Before starting a session, run `kuru memory history --check-wording` to
compare the selected mode's stored pool with the installed definition. For
another mode, use `kuru --mode jungian memory history --check-wording`.
`stored_pool` tells you whether that pool exists. `changed_parts` lists the
stable IDs that would receive new wording. Both detail and wording checks
require an existing store. Neither starts a conversation nor changes memory.

Runtime writes bind the resolved [mode and prompt versions](architecture.md#mode-versions)
to the selected session and originating project digest. Work done in a
turn records its turn ID. A separate operation such as a note correction or
manual dream has a receipt even when there is no turn. A standalone note
command uses the selected mode without inventing a session.

An actor's replies, private notes, findings, reports and summaries identify
the part or relationship and the digest of its instruction at dispatch.
Relationship wording can change with focus and visible members. The record
keeps just its digest. Runtime actions such as copying an input, recording a
tool result or changing membership have a separate runtime writer. One
transaction can hold an actor's proposal and a runtime progress marker.
The final public answer keeps its speaker, even if a later tool request had
no answer text. The journal, session changes and any empty-response notice
belong to the runtime.
Dream activity uses the same records on the candidate. Promotion preserves
them and undo leaves the original revisions in history.

When you open a pool after a built-in wording update, Kuru adopts the changed
instructions in one revision. A renamed part keeps its name and a retired
one stays archived. Their IDs, notes and conversations stay the same. A part
added by a dream keeps its own instruction. Reversing a dream restores the
roster with the adopted wording. A session already in progress continues
using the wording it opened with.

If another session changes the roster during adoption and the newer revision
still needs an update, reopen the project to compare again. Kuru never
overwrites the competing revision.

Note inspection, edits and forget follow the last published layout for that mode.
A layout change moves private history, notes and context summaries in one
revision before the mode next runs. Their owners and session limits stay the
same. Close competing sessions or resolve a pending dream before retrying a
blocked move. If Kuru names an owner with no destination, the previous layout
and its data remain available.

### Search retained words

Search an existing project without a provider or a new session. Use
`/search` while idle for the same query in a private terminal panel.
Select a hit with ↑ or ↓, press Enter to check and open its source, use ←
to return, and use → or ← for the next or previous page. Esc closes the
panel. The query never becomes a turn or a saved composer prompt. Ctrl+F
in the transcript still searches only that transcript.

```sh
kuru memory search "design decision"
kuru memory search --owner ID --session SESSION --kind note "release date"
kuru memory search --tools --order oldest --limit 5 "binary missing"
kuru memory search --tools --order oldest --cursor NEXT "binary missing"
kuru memory search --open SOURCE
kuru memory --personal search --kind profile "short examples"
```

Project search covers retained messages across modes and sessions, notes
with the transfers a part holds,
episodes, digests, current context summaries and state reports. The kind
names are `message`, `note`, `episode`, `digest`, `summary`, `report`,
`profile` and `tool`. Include tool results with `--tools` or select
`--kind tool`. A search never includes a dream candidate, reasoning, images,
tool arguments or provider state. A stored call and its companion text
are excluded together. The person's search can include the original public
input to a hook. A part only sees the input projected for that part.
Search a personal store separately with `memory --personal search`. This
local read includes personal notes and current profile entries, leaves
pending suggestions out, and never enables a project. Neither command
adds matches from ancestor directories.

Use 1 to 512 bytes of text with up to 16 distinct whitespace-separated
terms. Search lowercases Unicode, keeps punctuation literal and requires
every term as a substring. Exact phrases rank first, then the number of
matched occurrences (up to 16 per term), with newer sequences winning ties.
Use `--order newest` or `--order oldest` for sequence order alone. Current
summaries use the sequence of their last source. Without an owner filter,
identical spoken lines copied across streams in the same session and role
appear once. Earlier records with no known session show `null`.

Each JSON hit includes an excerpt around a match, available ownership,
session and mode, its logical address and a `source` token. Message addresses
use the [stable message ID](#addressing-a-stored-message). Pass the token
to `--open` under the same authority to check that the source still exists
and the wording still matches. Open shows the first 8 KiB and marks
longer sources as truncated. Rerun the original query with `--cursor`
and its `next` token for another page. Keep the authority, terms, filters
and order unchanged. A page holds up to 64 KiB and 1 to 50 hits, ten by
default. Search scans beyond the recent history window and keeps the best
1,024 matches. If `truncated` is true, narrow the query. A continuation
keeps the original revision's high-water mark and rechecks the eligible
matches against current contents. New appends need a fresh query. A stale
selection or cursor requires starting again.

A part with the `remember` tool may use `memory_search` for its eligible
history and public conversation in the current session, its own notes,
episodes, digests, summaries and permitted state timeline. It may target
an unattended item. The item's visibility rules apply before matching.
A fork includes the conversation it inherited. Those hits name the session
they came from.
An approved recipient, a project choice and a mode grant are all required
for separate personal recall. A search page is private data for the next
request. The project saves a receipt without the words or query. A part
can repeat words in its reply. [Configured hooks](protocols.md) can see
the arguments. Check command-line history before putting sensitive words
in a shell command.

The memory owner matches opened text in bounded batches. There is no
search index or extra readable copy on disk. A forget changes current
results. A promotion or compensating revision changes them to match the
resulting live store. Undo retains episodes and digests. Backups, exports
and older revisions retain their existing contents. Purge removes the
selected store. A separate backup or export remains wherever you wrote it.

### Compare memory revisions

Open `/memory-history` while idle to browse the 100 newest main revisions.
The private panel keeps your draft intact. Use ↑ and ↓ to choose a revision
and Enter to compare it to the newest one shown. Tab switches to retained
candidates, where Enter compares a candidate to its base and → opens the
next page when available. To choose both endpoints, press Space on the
first, move to the second and press Enter. Space on the first endpoint
again clears it. The panel shows up to 1000 changes within the shared
128 KiB budget and reports any omissions.

In a comparison, press Enter on a note or compaction to trace its origin.
For a removed record this opens the earlier side. Use ← to go back.
For longer lists or to narrow the comparison by owner, use the CLI below.

Copy two full hashes from `kuru memory history`. Run
`kuru memory diff FROM TO` to see what changed going from the first
revision to the second. Reversing the arguments reverses additions and
removals. You can inspect the existing store without a provider or session.
A revision with no schema record or an unsupported version cannot be used
for comparison, origin lookup or revert. A database read error or a timeout
leaves the version unknown.

The JSON result groups changes by mode and owner across the project.
Use `kuru --mode jungian memory diff FROM TO --owner ID` for one part or
relationship. Use the exact stored ID. Names and roles can change between
revisions. The result counts matching changes in `total` and reports the
exact number outside the displayed window in `omitted`. The default limit
is 100 records. Set `--limit` to a value from 1 to 1000. Groups and excerpts
share a 128 KiB serialized budget.

Durable notes can hold beliefs. Conversation rows, context summaries, state
reports, membership and relationships have separate kinds. A main-history
comparison can include private note excerpts up to 240 characters long.
`truncated` flags shortened excerpts. An absent excerpt can mean a missing
side, an unsupported text format or insufficient display space. Use the
record's `action` to distinguish `added`, `removed` and `changed`.
Other kinds show metadata only. A physical memory move or a receipt alone
does not count as a change to a record.

A learned parameter has its own `learned_value` record, even when no
stage changes. Its `parameter` is `strength`, `threshold` or `range` for a
part, or `capacity` for the mode. Omit `--owner` to include mode capacity.
Undoing a first adjustment can remove the stored value and return the
parameter to its declared starting value.

For a retained dream, copy the exact branch, base and head from
`kuru memory candidate-status BRANCH`. Use `BRANCH@BASE@HEAD` in either
position. For example, `kuru memory diff BASE BRANCH@BASE@HEAD` compares
the staged changes to their base. Candidate comparisons omit all excerpts.
Kuru refuses a missing, moved or unresolved selection. Read the status
again before retrying. Comparing revisions leaves both histories untouched.

### Trace a note to its source

Use the exact owner ID and signed sequence from the notes list or comparison.
`kuru memory blame ID --note SEQUENCE` reports the revision that introduced
the note and, for an edited or restored note, its latest write. A layout
move alone keeps the same origin. Choose the revision where the note was
present with `--at HASH` or `--at BRANCH@BASE@HEAD`. Omitting `--at`
selects current main.

The producer can be a recorded session and turn, an operation outside a
turn, or `unknown` for older or imported material without writer evidence.
Use `--summary SUMMARY_ID` in place of `--note SEQUENCE` to inspect a
compaction's own operation or turn and invocation. This identifies who
produced the summary. It cannot establish who first made a statement
inside it. Origin reports omit stored text.

### Revert notes for one part

In `/memory-history`, compare an earlier main revision to the latest one.
Select a note for a retained part in your current mode. When **r** is
available, press it to preview **all** affected notes for that part. Use
Space to change individual choices, then Enter to review the counts.
F2 confirms those choices. Esc cancels confirmation and Esc again closes
the panel. If the project has moved on, reopen the list and inspect the
changes again. If the outcome is unclear, inspect history before retrying.

Run `kuru memory revert ID --to HASH` with the part's exact ID in the
selected mode and a full hash from main history. Inspect the resulting
preview privately. It lists every affected sequence, the earlier and
current excerpts where present, and a `confirmation` token. A shortened
excerpt has `truncated` set. The preview leaves memory untouched.

| Preview action | When you confirm | Optional choice for this sequence |
| --- | --- | --- |
| `replace` | Restore earlier wording | `--keep N` keeps today's wording |
| `restore_forgotten` | Leave the absent note forgotten | `--restore N` brings it back |
| `forget_later` | Keep the later note | `--forget N` removes it from current memory |

Repeat the command with `--apply TOKEN`, replacing `TOKEN` with the
displayed value. Add each choice separately. For example, to keep the
new wording of note 4 and bring back only missing note 7, run
`kuru memory revert ID --to HASH --apply TOKEN --keep 4 --restore 7`.
**A selected forget removes a note from current memory. Its earlier
revisions remain readable.** Even a note forgotten by an earlier revert
stays absent until you explicitly restore it.

Kuru adds one revision and reports the previous, requested and resulting
hashes, each decision and individual forget receipts. Other parts and
later unrelated work stay intact. So do transfers held by this part: the
preview leaves them out, and a revert neither moves nor restores them. Conversations, compactions, state,
development, membership and relationships can still reflect the prior
wording. Candidate revisions are available for inspection only.

Both revisions must contain the same part. Kuru refuses stale or
incomplete previews, mismatched choices and empty changes. A preview
covers at most 1000 records, 128 KiB of serialized preview and 16 MiB
of earlier and current wording and item origins combined. If the change exceeds a
limit, inspect a closer revision. If another session writes, request and
review a fresh preview. After a lost reply, inspect history before
making any further change.

### Episodes in notes

A successful, nonblank reflection becomes an episode when the participant
has new settled history. In `/notes ID`, the selected episode shows its first
and last private row. With `kuru memory notes ID --limit 10`, check the
`derived` field. The episode gives its writing dream and time, logical
project history, mode, owner, session, and both source rows and turns.
Each interval uses only that owner's settled rows in that session. Sequence
numbers between those endpoints may belong to another stream.

The first page contains the newest notes in chronological order. Copy its
`next` token into `kuru memory notes ID --limit 10 --cursor TOKEN` to read the
preceding page at the same revision. A null token ends the snapshot.
`snapshot.historical` marks an older cut if memory changes while paging.
Use the same owner, mode and store each time. For personal summaries, use
`kuru memory --personal notes ID` with the same options. Personal rows run
newest first.

Blank replies, pending work and rejected dreams leave the interval available.
A first reflection with no attributable history may leave a plain dream
note. So does every reflection of a participant whose mode withholds its own
history. Kuru never infers source turns for such a note or for older summaries.
Compaction uses an independent cursor. The usual notes grant and context
budget apply to the text. Authorized parent notes keep the directory label
and the child's dreams cannot advance a parent's interval.

Undoing membership changes leaves the episode intact. To remove it from
current memory, use `kuru memory forget ID --note SEQUENCE` or the corresponding
personal command. Its receipt identifies the removed row. Earlier revisions
retain the record. Removal does not make a later dream claim those rows
again. Edits and a checked selective restore preserve the same source
evidence.

### Dream digests

A mode may declare [a count or finding trigger](../packages/kuru-core/README.md)
for an extra pass in a dream. With no declaration the pass is off.
Each eligible participant receives at most one additional tool-free request
using its own older notes, episodes and earlier digests. It gets no other
memory in that request. Shared stores, classified notes, transfers and
parent material stay out. Personal notes require the active project choice
and approved destination. Each digest uses the ordinary dream accounting,
request budget, cancellation and candidate publication.

Selection starts with the oldest eligible records. Each must fit 8 KiB.
A digest takes 2 to 32 direct inputs with at most 32 KiB of text and
64 total links including earlier sources. A digest with 32 or more links
stays readable and is left out of further consolidation. Every record
can have up to 64 surviving dependents so a removal receipt can list
them all. At that limit the selection skips the record and summaries that
cover it before requesting new text. A blank answer records nothing. No
finding is consumed until its digest is published.

A digest is optional. If its request fails, the dream report lists it under
that participant and keeps the other summaries and changes. An exit dream has
nobody to report to and stops instead. You can correct a note while a dream
is running. Before publishing, Kuru compares each new digest with the current
wording, so an outdated digest never hides your correction.

Open `/notes ID` and page through the digest to see the source sequences.
In `kuru memory notes ID`, a `derived.kind` of `digest` carries its owner,
session, writing dream, time, source revision, `direct` sequences and
`covered` sequences with proofs of their wording. The personal form is
`kuru memory --personal notes ID`. Sources remain individually readable.
When a mode requests substitution, ordinary recall skips the exact
covered wording before applying its window. This includes eligible parent
notes labeled with their directory. A correction makes the new wording
eligible immediately, subject to visibility and context bounds.

Undoing membership changes keeps digests. Forget one with
`kuru memory forget ID --note SEQUENCE` or the private notes panel.
Sources without other coverage become eligible again. If later digests
survive, `remaining_digests` names them and `warning` explains that they
may still reflect the removed record. The same applies when a selective
revert forgets several notes. Each receipt describes the committed
revision. Earlier versions remain in history.

### Recall of a classified note

A mode may offer an optional `item` kind when an actor uses `remember`
for its own project notes. The built-in modes keep ordinary notes. For a
classified note, `/notes ID` shows the kind and owner. `kuru memory notes ID`
also includes `origin` with the creation facts needed by the mode. A full
memory export keeps this information as `item_origin` on the message.

Changing what the owner recalls leaves the original readable here. For
example, a mode might bring a note back when the same condition returns,
or after a stage reaches promotion. Undoing that promotion restores the
previous rule outcome. A note never fades because time passed.

The owner's notes grant comes first. A mode using item rules considers
metadata for up to 256 recent notes. Up to 16 eligible notes enter ordinary
context, ranked by influence and then recency. A barred note contributes no
text or hidden count. An implicit item can raise the weight of an eligible
kind held by the same owner. It supplies no text. With no item rules, an
owner receives ordinary notes by recency. Previously classified notes stay
private when their declaration is absent.

Editing keeps the classification, sequence and creation facts. Forgetting
removes the current note and its origin together. Restoring a selected
note from history restores its origin, so the same access checks apply.
Kuru refuses to replace a note across conflicting origins. Earlier
revisions and independently authored summaries can still contain prior
wording. These rules apply only to project notes.

### Accounts and transfers

A mode may tie different accounts of an event or person. The notes panel
shows the selected owner's account as lived, known or contradicted. An
absent account creates no record. The tie itself grants no access to
another owner's notes. A silent state can affect which items come to mind
without having a mailbox.

A `transfer` row contains wording a peer explicitly shared. For a carried
contribution the panel identifies the original author, its current holder
and whether it is borrowed or unexamined. A pass moves the same sequence
to the next holder. If the mode requires consent, the recipient must allow
contact from both the current holder and the author on this turn.
A release ends automatic recall and keeps the holder
active. Another contribution can then occupy that slot.

A waiting message stays with its sender until the mode's condition is met.
The runtime checks the route, source visibility, contact consent and
current permissions when the recipient next has eligible work. It never
asks a model just to deliver mail. Delivery appends the message to the
recipient's conversation and closes the hold in one transaction. The
marker and activity notice contain no message text. A competing offer
cannot replace an occupied slot. If the route is already open, `queued`
means the message entered ordinary dispatch. `delivered` confirms that a
previously waiting message reached the recipient’s history.

Use `/notes ID` or `kuru memory notes ID` to inspect the current copy.
The command line includes `origin.transfer` with the status. Transfers
retain the exact shared wording, so editing and selective restoration
are unavailable. Forgetting a waiting copy cancels delivery. Forgetting
a delivered copy leaves the recipient's existing conversation and prior
history intact. No built-in mode currently requests transfers.

### Correct or forget a note

Choose the signed `sequence` from the notes view for the selected identity.
`kuru memory edit ID --note SEQUENCE --text TEXT` changes one current note.
The receipt names the mode, identity and sequence. One Dolt revision preserves
the note's position and role. **The original wording stays in history.**
Summaries, other dream notes and conversations remain unchanged and may still
reflect the old wording. The owning part normally sees only the new wording
when it reads the note. A mode can also request a private correction notice.

Use `/notes ID` or press Ctrl+N while idle to keep private text out of shell
history and command arguments. Select with ↑ and ↓, press `e` to edit, then
F2 to save. Ctrl+U clears the replacement, Enter inserts a newline and Esc
cancels. The replacement must contain text and fit within 8192 UTF-8 bytes.
If the wording changed while you edited it, reopen the view before trying
again. The command line edits the current text at the requested sequence.

`kuru memory edits ID --note SEQUENCE` reads recent changes, newest first.
Each entry records the editor (`person` or the owning `part`), revision and
previous wording. The default is 20 entries. Use `--limit` from 1 through
100 and check `truncated` for older changes or the 32 MiB result bound.

When you confirm a revert that replaces a live note's wording, the list
shows a `person` edit at the revert revision. The mode's usual correction
notice applies. Keeping a note or restoring a forgotten note adds no edit.
For a revert made before Kuru recorded these edits, use `memory blame`
and compare the revisions to inspect the change.

Press `f` then F2 to forget, or use `kuru memory forget ID --note SEQUENCE`.
Forgetting removes the selected sequence from active notes in its own revision,
even if someone changed its wording after you opened the view.
It retains conversations, other notes and older revisions. It provides no
secure erasure.

### Addressing a stored message

In `kuru-memory`, `MessageId` pairs the stored signed sequence with a
logical namespace. For example, a note ID has this shape with the project
digest shortened for display.

```json
{
  "namespace": {
    "history_scope": "project/…",
    "stream": { "kind": "notes", "mode": "ifs", "owner": "witness" }
  },
  "sequence": -7
}
```

Use the checked `MemoryStore::history_scope` and canonical owner. Select
`MessageStream::History` or `Notes` for a part or relationship. The store
resolves its physical location at the requested revision. Use `Named` for a
fixed stream such as a transcript, composer history or declared store.
IDs survive a layout move, later commits, reopening and checked restore of
the same history. They identify rows. An edit can change the wording at the
same ID. Candidates and live memory can contain different rows.

The privileged `MemoryStore` inspection API requires a separate authorized
`MessageScope` on every call. A session filter excludes all other sessions
and rows without recorded attribution. Omit the filter only with authority
to inspect the whole stream. IDs and cursors grant no access. Actors keep
their existing context rules and cannot request historical pages.

- `lookup_message` returns a typed row or definite absence. Forget removes
  the row from current memory. Pass an earlier full revision hash from the
  selected view's history to inspect its earlier wording.
- `message_page` takes a direction and a `MessageStart`. Use `From` with
  an optional revision and ID. The named row must exist and is included.
  With no ID, `Older` starts at the newest row and `Newer` at the oldest.
  Rows follow signed sequence order in the chosen direction.
- Request 1–1024 rows. Each serialized page fits in 32 MiB. An individually
  oversized row produces a `MessageRefusal` when reached as the first row.
  A nonempty `next` means more rows remain. Pass it unchanged to `Continue`
  on the same project instance, view, namespace, session and direction.
  A mismatch or missing anchor returns a typed refusal.

Both calls report the selected view and exact revision. When that revision
differs from the view's current head, `snapshot.historical` is true.
Continuations stay on the original commit across unrelated writes, forget,
layout changes and dream promotion, even if promotion inserts an earlier
sequence. Start a fresh page to see current memory. A restored project keeps
the IDs in its backup and requires a fresh cursor. The same rules apply on
the service owner, attached clients and read-only inspection handles.

### Private worker transcripts

Each delegated worker has its own record in project memory. The record
identifies its session, turn, initiating part and any parent worker. It holds
the brief, ordered private replies and tool exchanges, and the last confirmed
outcome. An unfinished record means no final checkpoint was confirmed.
Reading it never restarts the work.

Use `/workers` in the session or list its worker IDs from a terminal.
Both views group each page by turn ID and show workers in start order
within a turn. A turn can span pages. The pages follow the private index,
so the first page may include workers from different times.
The list contains identities and outcomes only. To save a private JSON copy,
select one ID and an unused path in a directory you trust.

```sh
kuru sessions workers SESSION_ID
kuru sessions worker-export SESSION_ID WORKER_ID --output private-worker.json
```

The export includes the revision, identity, brief and ordered messages.
It can contain sensitive tool arguments and results. The brief is limited
to 4 KiB and the subsequent typed messages to 1 MiB in total. In the
terminal, each list and the transcripts you open from it share one committed
revision. Reopen the list to refresh it.

Part history, memory search, session exports and forks omit these records.
Removing a session keeps them under its original ID. Project backups can
contain them. Purging the project removes the stored originals and leaves
any independently exported files in your care.

### Inspecting parts and relationships

`Harness::pool_review` reads the selected mode's membership, session focus
and last modeled report for each identity. Worker availability reflects
this runtime. Archived parts and relationships with inactive members remain
inspectable. Missing reports stay empty.

Press **t** on either list to review the selected identity's state timeline.
Each row shows the modeled activation, note, recording time, session and turn
or operation. These are the part's or relationship's reports about itself.
Use → for older rows and ← to return. Reports stay in that project, outside
the public transcript, activity feed, personal memory and directory cascade.

`kuru memory timeline ID` reads newest first. Its `rows` include stable
sequence numbers for that identity, with recording times in Unix milliseconds.
Set `--limit` to 1 through 1024 (default 50). Pass the opaque `next` value
as `--cursor` for the next page of the same revision. A historical page
can still show a removed report. Reopen without a cursor for current records.

`kuru memory forget ID --report SEQUENCE` removes only that report from
active memory. Removing the latest makes the preceding report current,
or clears current state if none remain. The receipt names the sequence
and confirms that earlier revisions remain. Reports do not expire.
The current value in an older database stays readable. Kuru starts its
timeline with newly recorded reports and never guesses missing timestamps.
Project export and backup include the timeline, and project purge removes
the store and its revision history.

`relationship_activity` starts a bounded read of one relationship's
formation and subsequent activations. Continue with `OlderActivity::read`
on the returned page. The continuation owns its immutable read attachment.
The last page reports whether formation was never recorded. Every new event
commits with membership, explicit focus or the settled turn that applied a
mode rule. It carries a session, any admitted turn and the proposer. A user
selection outside a turn has no turn ID. Session restore and a focus
countdown do not imply new activations. Storage uses reverse clock order
with a unique tie breaker. No historical date is inferred.

`relationship_page` uses the message rules above to page one relationship's
history or notes across sessions. It identifies private inputs, replies,
tool records and withheld content without their bodies. A completed
relationship answer records a digest in the same transaction. Plain
assistant text can be shown when it matches a public answer in that
project, mode, relationship and session. Equal wording in a draft cannot
prove which occurrence was spoken. Older text without proof stays private.
Ordinary note and dream summary text is shown separately. The runtime
filters visible text for secrets. Inspection never sends a model request.

### Pending dream candidates

Every new dream records its session, the candidate's creation identity and
the last staged revision with the validated dream report. The runtime checks
these against the exact private history, following only its bounded sequence
of checked merges. A log inherited from an earlier live dream, a later
unrelated write or an unfinished branch cannot prove completion. Earlier
live reports remain readable with the details they actually recorded.

Open `/dreams` to see published changes or `/dreams BRANCH` to inspect a
selected candidate. The read-only review lists additions, retirements,
developmental stage and parameter changes, screened refusal reasons and
summary counts. For a declared development step it shows the cause,
earlier and current standing and any role or active roster change.
Parameter history includes the originating part, code and both values.
It omits private
instructions, summary text and raw provider errors. Reading a report leaves
both revisions alone. Automatic dreams still publish as soon as they validate.

Dream candidate writes remain private until promotion. `kuru memory candidates`
and `/memory-candidates` list bounded pages of retained exact refs; the returned
cursor is opaque. Candidate status distinguishes an unchanged open ref, a ref
whose live base moved, an uncertain transition, and a resolved or missing ref.
Missing reports its operation outcome as unproved: closing or reopening a client
does not settle it. Explicit abandonment requires the exact inspected branch,
base, and head, settles any retained typed outcome, and rechecks all three under
the owner before transition. Changed, active, historical, ambiguous, or
uncertain refs remain intact. The candidate commands cannot force promotion,
merge private state or replay an earlier transition.

An explicit whole-dream decision requires the original creation identity
and the exact reviewed branch, base, head and final report. Kuru takes
exclusive dream ownership again, rechecks proposed membership and evaluates
any developmental changes against the recorded observations. Acceptance
uses the ordinary checked publication path. Unrelated conversation can
survive a live advance, but overlapping membership keeps both histories
intact and reports a conflict. Rejection discards the entire candidate,
including its summaries. Kuru checks earlier stages, learned values and
observation counts against the candidate's original base for rejection.
This lets you discard a verified proposal after another dream or undo
changed those values. Acceptance still checks the live values. Neither
action runs inference.

Kuru checks each stage against the roster in declaration order, after
applying accepted proposals. If a step would exceed capacity or replace
an independently changed part, `/dreams` shows the track number and
**roster conflict**. The track stays at its previous step. Other steps,
learned values and summaries can still be published. Publication counts
a fresh finding once even when a conflicting step also used it. A new
report of the code can qualify the same step again.

A mode may use declared observation codes to adjust strengths, thresholds,
activation ranges or participation capacity. A code records no private prose.
The latest finding for each part and code in that session counts once per
observed version. Multiple reports of one code before the next dream give
one increment. A later dream without a new observation keeps the value.
Fresh codes are available only on turns whose permission and tool rules
allow them. Values stay in project and mode memory, apart from the authored
limits. The shipped modes leave these rules empty.

Reviewed undo applies to the latest live dream that changed membership,
a developmental stage or learned values, even after a later summaries-only
dream. A compensating revision restores them together, including eligibility
to reconsider a released finding. A newer observed version stays consumed.
Added peers remain archived. Reaching the same stage again can reactivate
an unchanged addition with its earlier identity. Later live edits,
conversation, modeled reports, summaries, episodes, digests and private
records survive. An older selection cannot undo a newer change.

If a reply is lost, Kuru blocks further changes. Reopen `/dreams` and
press F2 to check the original outcome without retrying. An absent branch
alone proves neither acceptance nor rejection.
An incomplete candidate stays with the existing inspection and explicit
abandonment commands.

If the CLI loses the abandonment reply, it asks the owner once for the exact
request outcome. Only confirmed abandonment counts as success. If the owner
cannot prove the result, inspect the ref with
`kuru memory candidate-status BRANCH` before deciding on any further action.

`kuru memory purge --yes` is the explicit destructive control for one canonical
project. It removes that project's managed current Dolt store, revision history,
and recognised managed recovery trees, then prevents that project from being
automatically re-imported from a shared legacy SQLite source. It refuses an
active owner and never kills it. It retains original/shared legacy SQLite inputs
and migration snapshots, user exports and backups, other projects, engine cache,
and stable lock files. After memory removal, it removes that project's bounded
diagnostics ring. If an earlier purge records an incomplete operation, rerun the
same `kuru memory purge --yes` command: it removes only the recorded remaining
identities. It is not secure erasure and does not rewrite copies outside Kuru's
managed project store.

`kuru memory export` writes every application message, state, context-summary
and context-cursor record from one captured, committed `main` revision. It uses
JSON by default; `--format markdown`
renders the same records as JSON fenced blocks. Without `--output PATH`, JSON is
written to standard output. With `--output PATH`, Kuru completes a private staged
file before publishing a new destination and refuses to overwrite an existing
file. The manifest records the project scope, revision, schema version, counts,
and explicit exclusions for previous revisions, candidate branches, uncommitted
rows, operations, schema tables and [native reasoning](#native-reasoning).
Export never starts a provider, imports legacy SQLite data,
or creates a fresh memory store. It is a current committed snapshot, not a
historical-revision browser or a secure-erasure/archive facility.

This is a full-project export for its invoking owner, so it can include
producer-private state such as settled provider reasoning summaries. A summary
linked to saved native reasoning keeps its key, order and text in the export.
Kuru removes its linked provider item ID. Other summaries retain their original
fields. Treat the output as private project data. Conversation transcripts, peer context, fork
presentation, and session export do not project those records. During an active
selected-speaker turn, the existing TUI may show a bounded transient text-only
reasoning preview; it carries no provider coordinates, clears with the turn,
and is never a durable record. Only the producing actor can reuse a linked
summary with admitted reasoning in the same session.

The operational usage ledger is separate from the exported live-memory snapshot
and is not included in `memory export`. It belongs to the same managed project
store, so closing or purging that store also covers its ledger. Dream promotion,
abandonment and undo do not remove observed usage; `/cost` reads session usage
separately from conversation and note history.

## Usage ledger validation record

Before a writable open lets any usage through, every ledger-owned row on the
permanent usage branch must decode and be internally consistent. Reading every
row on every open would make start-up grow with the ledger, so the branch
records its own validation in its history and a later open relies on that
record instead of reading the rows again. The record is a durable convention,
not an implementation detail: other tools and later releases may meet it.

**Format.** One trailer line in a commit message on the usage branch:

```text
Kuru-Usage-State: <validator id> <state hash>
```

- The validator id is ASCII of at most 128 bytes and names the check that ran,
  by its version stem and the Kuru release (`kuru.usage.state.v5+<release>`).
- The state hash is exactly 32 characters of `[0-9a-v]`: the engine's content
  hash of the branch's `state` table, which depends only on the table's rows.
- Every ledger write commits the record for the content that write produced, in
  the same commit as the write (a subject such as `usage ledger v1 [<operation>]`,
  a blank line and the trailer). When an open validates a non-empty ledger whose
  head has no record for its content, it adds one empty commit, `usage ledger
  validation v1`, carrying it. A ledger with no usage row gets no such commit,
  so a new project's usage branch still holds only its adoption commit until the
  first write.

**Reading.** An open accepts a record only from the branch head's own message,
of at most 512 bytes, with exactly one trailer line, naming exactly this
release's validator and a hash equal to the live table's. It then decodes no
usage row. Every other message is the same as no record: a different release's
validator, a hash that no longer matches, a duplicated, malformed or oversize
line, or a commit made by a tool that does not write records.

**A missing, foreign or mismatched record means a re-check, never a refusal.**
The open then decodes every ledger-owned row, in key order and in bounded
pages, refuses only if a row is invalid, and records the result. The first open
after a Kuru upgrade (or downgrade) re-checks every usage row once, because the
validator id includes the release; the open after it decodes none. The cost of
that one re-check grows linearly with the ledger; see the
[usage scan scaling check](development.md#usage-scan-scaling-check) for the
measured rate and its bounds.

**While the store is open.** Every write validates the rows it writes with the
same function the full check uses, before it commits, and refuses if the
`state` table no longer has the content the open validated. That is the error
`usage ledger state changed outside its writer since validation; reopen to
revalidate`: nothing was written, and later writes refuse until a reopen
validates the ledger again. A write whose reply was lost is reconciled before
anything else changes the ledger, and a committed one keeps the ledger
writable.

**Compatibility.** The record adds no table, schema or schema version, so a
Kuru release that does not know it opens, validates and writes the ledger as
before: the trailer is only a line in a commit message. A write by such a
release leaves no record, and the next open by a release that knows it
re-checks the ledger once and records it. The check is row-local, so a check
that compares rows with one another must bump the validator id's version stem,
and no code but the ledger's own write path may write ledger-owned rows.

## Runtime and offline use

Every Kuru executable includes the pinned native Dolt archive and its license
notices. First memory use verifies and extracts those bytes locally; it needs no
network, compiler or separate engine installation. The cache is `tools/dolt`
inside the Kuru data directory; `memory.cache_dir` selects another location.
Installation runs the freshly extracted engine once to confirm its exact version
before activating it. Subsequent runs read every cached engine and license byte
for its pinned digest, revalidate the checked names and identities and then
reuse the engine without running it again to check its version: the cache
directory is named for that pinned version, so a matching digest identifies the
engine installation already checked. An intact cached engine that nonetheless
cannot run on this system is reported when its database server fails to start.
Independent opens perform those checks concurrently; the exclusive installation
lock is reserved for missing-cache extraction and atomic publication. Corrupt
existing caches fail before execution and remain preserved for inspection.

While an application command opens memory, Kuru shows one plain sentence about
what it is doing at that moment, and nothing else: no title, no label, no
elapsed time and no line when memory is ready. These five sentences are the
whole set; each ends with an ellipsis.

- `Opening this project's memory…` is true for the whole open and is shown
  first.
- `Getting Kuru's memory ready on this computer…` while Kuru unpacks or checks
  its bundled database engine for the first time on this computer, or waits for
  another copy of Kuru that is doing so.
- `Creating this project's memory…` while the project has no memory yet and this
  open creates it, including finishing an import or an interrupted setup.
- `Upgrading this project's memory…` while an existing project's memory is
  upgraded to this version of Kuru.
- `Waiting for another copy of Kuru to finish with this project's memory…` while
  another Kuru process holds the project's memory, often the previous command's
  service while it shuts down.

The sentence follows the work being done, not a count of internal steps: stages
that begin nothing a person would recognise keep the current sentence, and so
does any stage added later. A stage shorter than one check may never be shown:
while a new memory service starts Kuru checks its progress about every 10 ms,
and while it waits for another copy of Kuru, every 100 ms. On a terminal the
sentence is rewritten in place on one line, shortened with its ellipsis kept
when the terminal is narrow, and erased when memory is ready, so nothing
remains. When standard error is not a terminal, each new sentence is written
once, whole, on its own line. An interactive session whose
standard error is redirected but whose standard output is a terminal still shows
the sentence on that terminal before the interface takes the screen; it is
erased before the interface opens. That is the only case in which it goes
through standard output; command output, including JSON, never receives it, and
library callers receive nothing.
The sentence does not estimate time and does not prove a stage succeeded; the
command's ordinary result remains authoritative. The sentence cannot fail or
delay the open: the owner publishes what it is doing in a small activity record
that grants no authority, is never read to elect, attach, recover or retire, and
is removed when the owner closes. The command that started the service also
reads that record to keep waiting while the service makes progress, and to
report at once when the service's open failed or ended (see
[configuration](configuration.md)). If the record cannot be written the command
shows only the opening sentence and its wait sees no progress. When an
inspection command's own open installs the engine and cannot remove leftover
setup files, it prints one notice on a line of its own after the sentence is
erased and memory is ready, "Kuru could not remove some leftover setup files; it
will try again on a later start." when the stage is receipted, otherwise the
not-retried notice quoted below. A service started on behalf of a command has no
terminal and reports none.

The client and owner each report their own private protocol version. If Kuru
reports an incompatible memory service after an upgrade, finish the other
project sessions with the matching executable and let the previous owner
exit, then reopen the project. This check takes place before a session claim.
It requires no edits to project data, service records or locks.

For a linked Git worktree, the memory service checks the worktree's Git file
and the repository's matching return record. It uses the main checkout's
corresponding directory as the project, or the bare repository when there is
no main checkout. A branch-only subdirectory has a project identity even
when that path is absent from the main checkout. The service leaves the
missing directory untouched. Git itself need not be installed.

The owner's endpoint, the native session locks and the backup's project
identity all refer to that same project. Each session driver separately
checks its own workspace. Changing a worktree link cannot transfer a session
claim or a file permission to another directory.

Project memory commands identify the selected directory on standard error.
If the Git records disagree, Kuru warns you before using the opened
directory's independent memory. Removing a checkout leaves the shared
history intact. Running `kuru memory purge --yes` inside a linked worktree
removes the whole shared project's memory, including its other checkouts'
sessions. [Session selection](usage.md) keeps every session's tools local.
See [earlier worktree stores](#earlier-worktree-stores) for memory saved
before sharing.

Writable runtime commands attach to the private project memory service with
independent session driver claims. Attachments do not own the service process
and an inspection handle cannot stop it. A client can leave without affecting
the others. After the last attachment closes, the service finishes any work it
already accepted and shuts down immediately. It stops accepting connections,
retires its endpoint, reaps its exact Dolt child and only then releases
lifecycle authority. A later standalone command starts a successor after
shutdown completes. The old `memory.service_idle_timeout_secs` setting has no
effect on this sequence.

A new service waits for the command that started it to attach. Other clients can
come and go during that wait. If the command exits or stops waiting before it
attaches, its private startup pipe closes. The published service then shuts down
as soon as all other clients and accepted work have finished. If the command
stalls or is an older client without a pipe, the service logs a warning and
retires once empty after `memory.startup_timeout_secs` of silence since it
published its endpoint.

Once a command wins election it gets a fresh startup interval to wait for
the previous service to release its owner lock. It shows the waiting
sentence during shutdown and then starts or attaches to a successor.
If the lock stays held, the error names the previous service's shutdown.
If a successor's record replaces the endpoint
record after a command reads it and before the command verifies it, the command
treats the endpoint as not yet published and keeps waiting as it does for any
unpublished endpoint; a replacement that is not a private regular file is still
refused. On Windows as on Unix, a held record that the replacement unlinks
reads as unlinked rather than as an access denial, so a command whose held
record was replaced reads it as not yet published on both platforms.

For ordinary reads and writes the owner detects 30 seconds of SQL
inactivity. Successive queries, fetched rows and checked connection
changes can keep an operation moving for longer. The client waits up to
35 seconds for a reply or fresh progress from its own operation. Another
session's activity cannot extend that wait. A progress report never proves
that a write committed.

If a write reply disappears, Kuru checks the original request's exact
receipt. A matching main-view or usage receipt can confirm success before
the writer returns. Otherwise, recovery waits while the registered writer
makes progress. If that worker goes silent, Kuru can report the write as
still in flight. A missing receipt cannot establish failure while a worker
may still be running. Further writes stay blocked until the outcome is
known.

A writable session keeps at least one attachment across a cancelled or failed
memory call. Kuru does not resend the request; the reply is still recovered from
its durable receipt. When a call on the session's main connection is cancelled or
fails, the client keeps that connection open, unused, and opens a replacement to
the same service generation. It closes the old connection only after the
replacement has completed its handshake, so pressing Esc during a memory call
does not stop the service under a running session. A replacement never elects or
starts a service. Read-only commands hold no such connection: a read-only call
that was cancelled after the service retired reports "the memory service ended
while this read-only command was disconnected; run the command again". Read-only
commands never start a service, and a writable command's service retires as soon
as the command exits.

A cancelled request can still leave the next call disconnected in three
cases.

- The service closes a live client's only connection, for example after
  a malformed request frame.
- The owner refuses the replacement while at its attachment limit or
  settling an explicit candidate abandonment, then ends the abandoned
  transfer after 35 seconds of silence.
- A call drops outside an async runtime, so the next call must open the
  replacement itself.

Immediately after cancellation, explicit candidate abandonment from
the same session may report an active client. It can proceed once the
cancelled request finishes.

After the first conversation/runtime command (`kuru run`, `kuru dream`,
`kuru undo-dream`, the TUI, or `kuru serve`) opens a writable project store, the
application shows one informational local notice per project. Headless commands
write one stderr line before their work: it starts `Memory is ready at
"DIRECTORY".`, states that memory and chat do not expire automatically, and
points to `kuru memory --help`. The TUI instead shows the status-line indicator
`Memory ready · kept until removed · /status · "DIRECTORY"` until the first key
or paste; it is never a conversation entry, and `/status` always repeats the
directory. `kuru memory --help` lists `kuru memory notes ID`,
`kuru memory timeline ID`,
`kuru memory edit ID --note SEQUENCE --text TEXT`,
`kuru memory edits ID --note SEQUENCE`,
`kuru memory export --format json --output PATH`,
`kuru memory forget ID --note SEQUENCE`,
`kuru memory forget ID --report SEQUENCE`, and `kuru memory purge --help`. The
notice records only that this project/version was displayed, after stderr is
flushed or the TUI frame containing the indicator is complete. It is not sent to
a provider or added to a peer conversation. Memory and chat do not expire automatically; forgetting a
selected active note retains prior Dolt revisions.

`memory.offline` remains accepted for configuration compatibility; bundled engine
provisioning always works offline. An explicit `memory.dolt_binary` is an optional
development override and must report the supported exact version. During a fresh
installation or an override check, Kuru observes bounded output, pipe closure
and process exit. A silent probe fails and Kuru retains its private files until
the probe exits. The authoritative engine and platform pins live in
`packages/kuru-memory/support/dolt-assets.json`.
Provider access is configured independently; `--provider demo` needs no inference
service. Build-time preparation is described in
[development](development.md#bundled-engine-build-inputs).

Fresh `--help`, `--version`, `config` and `update` do not provision a memory engine.
Reading saved project preferences requires an existing store. See
[configuration](configuration.md) for data-directory and startup options.

## Personal identity

One Kuru data directory can hold one local identity. The private
`personal/identity.json` record contains a random identifier and its
scope. The corresponding database lives at
`personal/<identity digest>/store`. Project stores remain under
`memory/<project digest>`. Changing a provider account leaves both
addresses alone.

The personal database has its own Dolt history. Personal history lists revisions.
Individual write inspection, mode wording checks and note reverts use project history. Clients in different
projects can share one owner for this database. It records the originating
session with each note. A personal read selects one owner's notes or
one named store under one mode. Conversations, private actor histories
and session state stay in the project that created them.

### Choose personal memory here

After workspace review, look above the conversation for **Personal memory
here?** You can keep typing. Personal memory stays off until you choose
`/personal on`. Choose `/personal off` to record a refusal or turn it off
later. Neither command removes records. Find the current state in `/status`.

The answer applies to one project and its linked Git worktrees. A child
directory has its own answer. `/parents` limits project inheritance
independently. Kuru saves both settings privately. Repository configuration
cannot enable personal memory. Local headless, piped and scheduled runs
use the answer in their selected data directory. A first headless run
leaves the question open. Requests sent by other clients through A2A
or MCP cannot use a local session's personal memory permission.

Enabling creates the local identity and its own store if needed. When
the question shows the current recipient in full, your answer also
approves sharing this project's mode-selected personal records with that
recipient. Approval for project history alone leaves personal records
withheld. For a new recipient, type `/personal`, check the displayed
ChatGPT account or Responses endpoint, then type `/personal approve`.
Widen the terminal if the recipient does not fit. The offline demo
has no external recipient.

A missing or damaged private choice leaves access unavailable. A restored
or replaced store requires a fresh `/personal on` in each project. Inspect
the current identity and recipient before choosing again.

Each mode names which parts, relationships and shared stores can keep
records across projects. Built-in modes keep notes and stores in the
project. Choosing personal memory never moves
existing records. A mode selecting personal notes or stores can read up
to 16 recent records per permitted location. Each personal write requires
an explicit `personal` scope when the actor calls `remember`. A withheld
location stays inaccessible, including for writes. Parent project reads
and personal reads have independent controls.

When an actor can write personal notes or stores, project history keeps
the call ID and name and omits note arguments and accompanying text.
A profile suggestion also hides any note arguments in that same reply.
Profile access alone leaves ordinary project-only note calls intact when
they occur separately.

If a choice or recipient changes during a turn, Kuru checks it again
before sending more personal context, including a retry. It cannot
recall an already sent request. The conversation can retain the part's
reply, even after you turn off personal memory.

A part can answer you and save something in one step. Text beside a call to
`remember_profile`, or beside a personal or classified note, could repeat what
the call keeps private. Kuru does not show that text. It tells the part so and
asks for the answer again. An unclear destination counts as private, such as
a note without a scope from a part that also has personal storage. Text
beside an ordinary project note or any other call is shown.

When replaying private history or compressing it for context, Kuru keeps
the link between a `remember`, `remember_profile` or `revise_note` call and its receipt. It
leaves out the call's arguments and accompanying text, including for
older calls whose original audience is unknown. Earlier replies and
summaries remain in history.

### Personal profile

Keep statements about yourself here, such as a preferred name, a preference
for short examples or a standing request. The profile belongs to the local
identity. A part keeps its own interpretations in its notes. Changing the
mode or switching projects leaves the profile in place.

```sh
kuru memory --personal profile add --kind preference --text "Prefer short examples"
kuru memory --personal profile list --limit 10
kuru memory --personal profile correct 42 --kind request --text "Use metric units"
kuru memory --personal profile forget 42
```

Choose `fact`, `preference` or `request`. Replace `42` with the entry's
`sequence` from the list. To keep private wording out of command history
and the process list, omit `--text` and pipe up to 4096 bytes of nonblank
UTF-8 into add or correct. The list returns the newest 20 entries by
default. Choose 1 through 50 and continue with `--cursor TOKEN` from
`next`. Reopen the list after the personal store changes.

Each entry identifies you or the contributing part. For a part, review
the originating project, mode, session and turn. A correction retains
the original author and records you as editor. Forget removes one current
entry or discards a pending suggestion. Earlier wording can survive in
revisions, backups and exports. Personal backup, restore and purge include
the profile. Export includes current entries and pending suggestions.

In each built-in mode, an eligible active part can read confirmed entries
and suggest additions or corrections. Even a direct addition from another
mode stays out of these prompts until you confirm it.

Modes grant reading and direct writing separately. Omitting
`memory.profile` grants neither permission. An approved reader receives
up to 16 recent eligible entries,
subject to the context budget. A direct writer can add an entry without
prompting you. Parts cannot change existing entries. A mode can limit
reading to human-confirmed entries and let readers suggest changes.
Pending suggestions stay out of requests. The shared profile never
follows a parent-directory grant.

In an enabled project, open `/personal profile` while idle. Use ↑ and ↓
to select an entry, PgUp and PgDn to read, and → for older entries.
For a suggestion or unconfirmed addition from this project, press
**c** and review the entry and its source. A correction also shows the
wording it will replace. **F2** confirms, **Esc** cancels. Confirmation
allows the wording to reach eligible readers across enabled projects.
If the store, recipient, grant or original changes, review again.
Stale corrections can be discarded with `profile forget` using the
suggestion's own number.

Configured [tool hooks](configuration.md#lifecycle-hooks) can see
`remember_profile` arguments. A pre-tool hook can rewrite them. Review
these commands before trusting the workspace. Kuru records hook outcomes
and a bounded tool receipt. It withholds free-form hook denial reasons and
annotations for this call to prevent copies in project history.

### Dreaming with personal memory

A part that keeps personal notes also keeps its dream summaries there.
Kuru keeps the private reflection out of project conversation history.
When personal memory is off, Kuru skips those summaries. Project changes
and the other parts' summaries stay in the project.

If a dream changes both stores, Kuru stages both sets of changes privately.
Review marks dreams that include personal summaries. Accepting applies the
whole dream. Rejecting leaves the records in both stores unchanged. Undo
reverses the project's membership or stage change and leaves personal
summaries in place. You can reject a staged dream after signing out.
Keep the original personal store enabled here to resolve its candidate.

If rejection stops after Kuru discards the personal draft, inspect the same
project candidate again and choose **Reject** to finish. A confirmed
personal rejection rules out acceptance. The `candidate-abandon` command
also checks and discards the linked personal draft, including when Kuru
stopped before the final report. A changed store or uncertain result stops
the operation. Keep both stores and reopen the original project to check
the outcome. For an older proposal whose final report is the only link to
personal memory, use `/dreams BRANCH` to review and reject it.

Publishing a mixed dream waits for the memory requests that are already
running, first in the project's store and then in the personal one. A store
that is still waiting serves every session, and new sessions can open both
stores. Once the project's store is ready, it refuses that project's requests
until publication ends, including while the personal store still waits. A
refused request was not started. Nothing was read or changed, so it can be
tried again.

Cancelling the dream ends the wait. Publication does not wait for a backup.
Kuru reconciles independent changes in either store, including notes added
since review began. A conflicting edit, repeated movement during publication
or an active backup stops acceptance with both live stores unchanged.

Close standalone readers if the stores are busy. If publication stops
between stores, reopen the original project with the same data directory.
Kuru checks both stores and finishes an accepted decision before allowing
new reads. It never runs the dream again to recover it. Keep the original
checkout, both stores and their private records together if a check fails.

### Inspect, remove and recover personal records

Use `kuru memory --personal` to select only this data directory's personal
store. These commands work after sign-out and independently of workspace
configuration or a project's conversation settings. Only an explicit
`profile add` can initialize an identity and store here. That operation
leaves project sharing off unless you enable it separately. The selected
scope and exclusions go to stderr.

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

Choose an exact part or relationship ID, or `store/NAME` for a named
store. The mode defaults to `ifs`. Notes return the newest records first.
Use the selected row's `id.sequence` with the same mode and address to
forget it. This removes one current record. Earlier revisions, backups
and exports can still contain it. Export captures the active snapshot.
Backup preserves the full dataset, including prior revisions. Choose a
destination outside the private `personal` directory. For a backup,
choose a new name inside an existing owner-private directory.

Project purge retains personal memory. To remove the personal store across
all projects, close its users and run `kuru memory --personal purge --yes`.
This keeps the identity marker, project stores, private configuration,
exports and backups. After an interrupted purge, repeat the same command
to finish removing its recorded targets. Purge cannot ensure secure erasure.

To recover a backup into an absent store, use
`kuru memory --personal restore /private/backups/person` with the same
data directory identity. The location of that directory can change. Kuru
checks the marker, historical scope and SQL origin, then opens the restored
dataset with a new local store instance. `--remap-project` cannot change
the person or convert a project image. A personal image alone cannot
recreate a lost marker.

Keep the whole `personal` directory together in an offline backup of the
private data directory. A project backup excludes it. If the marker is
missing, ambiguous, damaged or mismatched, preserve the directory and
restore the matching marker and data together while Kuru is stopped.
Kuru refuses to replace a marker in an existing personal directory.
An identity record alone grants no access to personal content.

## Parent directories

Run `kuru memory parents` or use `/parents` while idle to inspect the
existing stores above this project in the same Kuru data directory. The
list starts at the nearest parent, skips missing stores and names the
reason for a failed check. A linked worktree uses the parents of its
corresponding path in the main checkout.

On each turn and dream a part or relationship can read its own notes and
rolling summaries from these directories. Both the mode and stable identity
must match. A mode can also read a shared store declared in both projects
when that identity has read access. The current phase and visibility rules
apply. A classified note, carried record or waiting message belongs to
the parent’s local rules and stays there. These rows do not use up the
child's window of ordinary notes. When a mode assigns an address to
personal memory, an older project address with the same name cannot
stand in for it. Parent transcripts, private histories, state reports,
membership, preferences and unpublished dreams also stay in the parent.

Kuru labels each inherited row with its directory and treats it as optional
data. It keeps local context first, then the nearest parent's records, and
counts omitted notes and summaries in the context report. Each operation
uses one committed revision per parent and closes every reader before
inference. If a parent changes during the read, needs maintenance or cannot
be checked, Kuru names the omission and continues. The next turn checks
again. These reads grant no workspace, instruction or tool access.

In the terminal, `/status` includes a count of active parents after the
first check. Use `/parents` to see the numbered directories and current
destination. If a parent needs confirmation, check its name and use
`/parents approve N` for that number. A changed list, login or destination
requires a fresh inspection. The choice belongs to this parent store and
the selected ChatGPT account or Responses endpoint. Another child using
the same destination can reuse it. Changing an API key alone keeps the
same endpoint. The offline demo has no external recipient.

Headless runs leave out unconfirmed sources and report them on standard
error. A trusted workspace cannot grant confirmation. The standalone
`kuru memory parents` checks physical access without selecting a provider.

`kuru memory parents stop` or `/parents stop` sets a private limit here.
Projects in this directory and below it stop looking above this point.
A child can still see this directory's own store. The limit works even if
this directory has no memory. Run the same command with `allow` here to
remove the limit. Each higher directory keeps its own setting.

These choices live in private user state, outside the database and workspace
configuration. A stop survives a project purge. If a setting is unreadable,
discovery stops there with a warning. The CLI can inspect and change the
limit even when repository configuration is invalid.

Open the named project directly to upgrade its database or use
`kuru memory notes` and `kuru memory forget` there. Project writes,
dreams and undo stay local. Forget, purge, export and backup in a child
cover only that child's project. The child can retain answers or notes it
generated using a parent as context. Removing the original does not erase
those later records.

## Earlier worktree stores

If a verified linked checkout already has memory at its own directory,
Kuru announces it once when you start a session there. New conversations
use shared project memory. The earlier store keeps its original data and
history. Kuru never merges the two.

Run these commands inside that checkout. For another worktree, replace
`.` with an absolute directory or a path below `-C`. Parent components
(`..`) are refused. The selector names a workspace, so you do not need
the private database path.

```sh
kuru memory --separate-store . status
kuru memory --separate-store . history
kuru memory --separate-store . history --revision HASH
kuru sessions --separate-store .
kuru sessions --separate-store . export SESSION_ID --output conversation.md
kuru memory --separate-store . export --output earlier.json
kuru memory --separate-store . backup /private/backups/earlier
kuru memory verify /private/backups/earlier
```

Inspection reads the existing supported schema without upgrading it.
`--check-wording` compares the current project's mode and is unavailable
on a separate store.
The session list includes removed entries and their lifecycle state.
To use the old history as a project again, [restore the verified
backup](#backup-and-recovery) into an absent target with `--remap-project`.
Choose a fresh directory if the shared project already has memory.

To remove only the earlier store and its managed history, run
`kuru memory --separate-store . purge --yes`. Check the named directory
carefully. Omitting `--separate-store .` selects the whole shared project.
Keep the checkout available until you finish these operations. A missing
or unverified Git link cannot select a separate store.

## Existing SQLite data

Close older Kuru sessions before upgrading. The first mutable open imports the
current project's data from `memory.sqlite3`. Kuru preserves the original and a
consistent full snapshot under `memory/legacy/`, including committed WAL data.
It compares imported rows before activating the new Dolt store. Other projects
remain in the original and snapshot until opened and imported in their own scope.

The new database lives under `memory/<canonical-project-hash>/`. Once activated,
Kuru reads and writes Dolt. Keep the original and snapshots until you have checked
all projects you intend to retain. Do not run an older SQLite-writing Kuru against
the same data directory after migration; its new writes will not update Dolt.

If migration fails, the original remains preserved. A staging directory is never
treated as the active store. A completed import can be resumed after validation;
partial or superseded imports are stopped and preserved under `memory/interrupted`
before retry. Unknown data fails explicitly. Correct the reported error and retry;
do not delete the source or bypass identity checks to force an import.

Memory-owned directories must remain private. On macOS and Linux, if Kuru
rejects a real directory owned by the current user because it grants group or
other access, it names that exact directory and asks you to restrict it to mode
0700 before retrying. This applies to project data, managed Dolt cache and
version directories, cold probes, installation destinations, and private server
directories, whether or not legacy SQLite is present. Kuru never changes the
mode automatically and does not offer that remedy for a link or foreign-owned
path. On Windows, correct the project data directory's owner-only access using
native file security settings and retry; managed runtime and server directories
retain their native filesystem diagnostics rather than receiving a Unix mode
instruction. Kuru leaves the rejected directory and its permissions unchanged;
correct the reported exact path before retrying.

## Schema upgrades

Schema 9 adds a monotonically increasing version to each project state row.
Existing values retain their exact bytes and start at version zero. Every
overwrite, including an equal-value write or a turn checkpoint, advances that
row's version. Conditional publication compares explicit absent/version
expectations and writes its complete batch in one transaction; a stale
expectation changes no values, messages, receipts or revisions. Dream writes
advance only their candidate's versions until exact promotion. Historical views
retain their schema; older binaries refuse a schema they do not understand.
Concurrent conversation admission remains gated by the conversation-driver lease.

Schema 10 separates each mode's membership from its identity reports. Membership
changes compare the loaded row version before publishing; a report replaces only
that identity's last report. Focus belongs to the session row, so another session's
checkpoint cannot replace it. Dreams change membership on their candidate, and
undo adds a compensating membership revision without rewriting reports or session
state. Retired identities and their reports remain
available for inspection.

Dream reconciliation selects an exact private head and live revision under the
existing owner write guard. It refuses overlapping membership versions before a
native merge, including equal-value changes, and preserves a clean candidate on
conflict. Nonoverlapping session records, reports and histories merge into the
candidate before fast-forward publication. A definite moved live revision is a
no-effect retry, with the runtime retaining a three-attempt budget.

Lost replies are resolved from the original branch/private-head/live tuple.
Only an exact fast-forward target or a commit with the two ordered expected
parents proves a committed merge. An unchanged private head proves only that the
request was not committed; it does not reconstruct a lost conflict or no-op reply.
Unknown requests and ambiguous or dirty refs remain fenced. Checked recovery
returns a fresh handle with its effective promotion base while retaining the
original creation and request identities. Read-only inspection does not replay,
promote or abandon a candidate.

The upgrade reads the latest legacy topology inside its staged migration and
materializes membership and every report, including extra report identities. It
keeps the original topology bytes unchanged. Malformed input or a conflicting
destination refuses the whole upgrade. Legacy project-wide focus is not assigned
to a session. Historical candidates retain their schema.

Schema 11 adds a nullable workspace origin to the session catalog. A checked
creation or fork records the starting directory and native identity together
with the new session. A fork keeps the source transcript boundary and records
its own destination. Later catalog updates preserve the origin. The migration
leaves earlier sessions and their revision history intact, with no inferred
directory identity. Export and backup may include local directory names.
These records grant no access to files or tools.

Schema 12 adds an optional `item_origin` to each message. Classified
project notes and deliberate transfers carry it. All existing rows keep their exact content and
sequence with no origin assigned. Pre-upgrade history remains readable.
The first writable open applies the change through the same checked
publication process. Older writers refuse the newer schema.

Schema 13 adds optional `origin_turn` and `derived` fields to messages.
Only an attributed live private row gets a turn. The candidate joins rows
from that actor and session to the settled primary turns on its captured
revision. Publication advances the project cursor for the covered history,
including when the summary lives in coordinated personal memory. A full
export includes this evidence. Earlier rows keep both fields unset.

Schema 14 adds `digest_sources`. Its two indexes let ordinary recall
exclude covered sequences and let a receipt find dependents without
scanning every summary. The table stores only sequence pairs and whether
the wording still matches. The full evidence stays in the derived row.
Both change in the same transaction. An upgrade starts with empty coverage.

Schema 15 reserves extra storage for protected session labels. The label
limit stays at 1,024 UTF-8 bytes. Upgrading preserves existing text and
leaves plaintext projects unsealed.

In a protected conversion image, the bundled engine reconstructs every
retained revision under a new SQL identity. The owner authenticates a
separate, immutable branch mapping original revision names to the new
commits. A missing, dirty or replaced mapping blocks the open. Existing
revision links and accepted write receipts still name the same history.
A native restore keeps the links and receives a fresh instance for new
writes. Ordinary upgrades never run the conversion worker.

The worker refuses unrecognized tables or branches, dirty work, tags
and remotes. It checks each changed row and commit parent before a
stage can be used. Commit names, parent links, operation kinds, row
identifiers, dates and payload sizes remain visible to the database.
Encryption uses fresh randomness. Simultaneous writes to the same
cell can therefore conflict even when the wording matches. A live
candidate keeps its conflict for explicit review. During reconstruction
of an already accepted two-parent commit, the worker compares both full
rows after decryption and checks the result against the original commit.

Existing-project sealing requires exclusive maintenance. A project
control record tracks the physical original and private replacement.
The owner authenticates the replacement, compares its branches and
opens it again at the active path before removing the original.
Purge and restore both refuse to overtake an interrupted conversion.

If the process stops before publication, the next ordinary writable
open can restore the exact original and retire the unpublished stage.
If publication already occurred, the protected project stays active.
An explicit retry verifies it again and finishes removal of the previous
copy. Until that succeeds the control record reports pending cleanup and
the old copy can still contain plaintext. Keep the whole data directory
together through recovery. Removal does not guarantee secure erasure.
Earlier backups, readable exports and preserved SQLite files remain as
they were.

Complete topology reads use one captured committed revision. Small reads use a
bounded versioned batch; larger inventories use bounded pages from an immutable
read cut. Updates between pages cannot mix revisions, and closing a cut releases
only its own reader. Page bounds do not limit the number of retained identities;
individual larger records remain subject to the existing service envelope.

The session list, public export and settled-turn picker each use one
committed revision throughout their reads. Other sessions may continue
writing. A fork keeps the selected public prefix and uses the project's
current memory. Private histories and topology stay with the project.
Only completed reads count as progress during a long predecessor walk.

Writable opens apply compatible Dolt schema upgrades in order before making a
store available. Each step is built on an isolated internal branch and reaches
`main` only through a checked fast-forward after its committed receipt and
schema are validated. Failed or interrupted attempts remain preserved for
inspection; Kuru does not reset or delete them during startup. A read-only open
reports an older supported schema without changing it, and an unknown future or
inconsistent schema fails without modifying the store.

If Kuru reports `newer_memory_schema`, keep the project directory and backup
intact and open them with a newer Kuru. The message identifies the project
schema or the independently versioned usage ledger, the version found and the
highest supported version. Opening memory stops before upgrades or recovery.
Restoring a newer backup leaves the target absent. A running memory service
advertising a newer project version also refuses admission before any session
request. Reinstalling an older executable cannot downgrade the data.

Startup also stops when retained migration attempts are ambiguous or exceed its
bounded inventory. It preserves those branches and reports the condition for
recovery rather than deleting or resetting history.

Schema 3 adds an explicit message-content format. Existing rows retain their
exact strings under `text-v1`, including strings that look like JSON. Typed
message writes use `typed-v1`, which stores an ordered block payload separately
from the row's role. Raw note/text appends remain text records. Readers use each
view's schema and format; malformed or unknown formats fail explicitly rather
than fall back to text. Supported old revisions and candidate branches remain
readable without rewriting them. Typed writes require an upgraded view.

Memory exports include the content format and use export format version 3.
Consumers must inspect that version, each message's optional session identity,
and the per-message discriminator rather than assume every content string is
ordinary prose. JSON preserves unattributed legacy messages with a null session
identity and preserves strict context summaries and cursors as separate record
kinds. Markdown identifies the same structured records. This does not add an
export-import command or rewrite existing user exports.

Schema 4 retains compact indexed operation receipts across later writes for
exact internal write-outcome checks. Existing
schema-1-through-4 candidate branches keep their historical schema and remain
inspectable; they are not rewritten or promoted across an upgraded main. An
older Kuru binary that does not understand schema 4 refuses the upgraded store.
Replacing the executable with an older release does not downgrade memory; use
a compatible Kuru to reopen it. Original legacy SQLite data remains intact.

Schema 5 adds nullable physical session provenance to the global message
sequence and strict context-summary/cursor tables. New conversation transcript
and actor-history writes carry their session identity. Existing and imported
rows remain unattributed rather than being assigned to a guessed session; they
remain available to explicit inspection, export and recovery. The ordinary
conversation-driver lease remains in force while later Phase 2 work integrates
concurrent admission. Context assembly already admits bounded same-actor current
summaries from other sessions only through the mode's own-history visibility and
memory namespace. It keeps the current session's cursor-selected summary
separate, omits older shared summaries whole when the model budget requires it,
and never substitutes another session's raw rows or private reasoning sidecars.

Schema 8 records each published schema step. Every opening checks the retained
upgrade branches, and before schema 8 it checked each one in full: its committed
schema, receipt, parent and place in history. From schema 8, the commit that
publishes a step also records the step's branch, the commit it was built on,
its receipt and its definition in `kuru_migration_publications`. Later opens
check a recorded branch against that record, from `main`'s own history, instead
of checking it in full. Every check still has to pass: the branch has no
uncommitted changes, its head's only parent is the recorded base, both are in
`main`'s history, and the head carries the recorded schema and receipt. A
recorded branch that has since been deleted is accepted while its recorded base
is still in that history. A branch without a record, such as a failed attempt,
is still checked in full. If a record disagrees with the store in any way, the
open fails without changing anything and without falling back to the full check.
No record is ever inferred from a branch's name.

The first writable open after updating to a release with schema 8 upgrades an
existing project once. That open checks the retained branches in full one last
time, and the schema-8 step records every branch that check accepted, in the
same commit. Like any schema upgrade, this open starts the database twice: once
to upgrade, and once to reopen the upgraded store. Until that writable open
happens, a read-only command on the project, such as inspection or export,
fails with `memory schema version 7 requires writable upgrade to 8`.
This is the same refusal every pending schema step produces, and it changes
nothing. Projects created from the store template after the update start at
schema 16 with publication records, state versions, split topology storage,
workspace identities, classified notes, episode sources, digest links and
private native attachments.

The SQL schema version is independent from the format-1 `ready.json` activation
record, the database identity record, and the supervisor protocol. An old dream
candidate stays on its recorded historical schema and remains stale if `main`
has since advanced; it is never silently rewritten by an upgrade.

## Native reasoning

Schema 16 adds a nullable `messages.continuation` column. Existing rows
remain empty in that column. A successful turn-bound Responses call can
attach encrypted reasoning to the producing part's private assistant row.
The session, turn, invocation, item order and recipient bind the record.
The existing project protection setting also covers these bytes.

When the mode allows that actor's own history, the connector can
[resupply the complete group](protocols.md#saved-reasoning) with the
matching assistant and tool results. Compaction advances a cursor and
leaves older attachments stored. Withdrawing history access also preserves
the records. A fork starts with public transcript content alone.

A reasoning item alone creates no assistant row. A blank summary leaves the
ordinary response available without attaching a partial group. The omission
count covers incomplete, oversized or refused groups for the current request,
including across a tool exchange. Other recipients and redacted assistant
rows stay outside the count.

The attachment stays out of inspection, search, provider diagnostics,
conversation history and exports. A memory export lists the exclusion and
its count in `provenance.excluded_native_continuations`. Project backup and
restore preserve the private data. Project purge removes it with its store.

## New projects and the store template

New projects are created from a per-machine store template: a copy of a store
that has already run every schema step. With the template for this release
already on the machine, a new project opens with two database starts: one that
adopts the copy, validates it and marks it ready in its staging directory, and
the ordinary start at the project's own path. No schema step runs for it.

The first new project on a machine, and the first after an update that changes
the template's key (a new schema step, engine version or store-creation
statement), builds the template first: every schema step runs once, on one
database start, and the project is then copied from the result, in three
starts. That first open does about as much work as building the store directly;
every later new project skips the schema steps. The template is shared by every
data directory that uses the same engine cache.

While a new project is created, whether it is copied from the template, the
template is built first, or the project is built directly, Kuru shows
`Creating this project's memory…` (after `Getting Kuru's memory ready on this
computer…` while a first launch unpacks the engine). Building the template is
part of creating the project, so the sentence stays the same throughout and
no other sentence is shown for it.

A new project is built directly instead, in its own staging directory, also
with two database starts: one that initializes the store, imports any legacy
data, runs every schema step, validates the result and marks it ready in its
staging directory, and the ordinary start at the project's own path, which
validates it again. It is slower than a copy only because it runs the schema
steps. A project is built directly when:

- it imports legacy SQLite data (the import runs before the schema steps);
- `memory.dolt_binary` names a development engine, because the template's key
  binds the bundled engine;
- another Kuru open is building the template or moving a damaged one aside at
  that moment: a new project never waits for another one's build, and only
  another Kuru open that is still using the template makes it busy;
- the template's directory or lock file cannot be opened, locked or verified,
  which is logged as a warning in the memory service log; or
- a template this open did not build fails a check while it is copied. A
  partial copy is preserved under `memory/interrupted/` without starting a
  database. A template whose own bytes failed the check is moved aside, and the
  next new project builds a fresh one; an I/O error leaves it in place.

None of these is an error: the project opens as before, only more slowly.

The one damaged-template case you can see is a copy that the project's own
database refuses after copying it: adoption finds an identity other than the
template's placeholder, or the shape check finds anything but the expected
branches, commits, schema and placeholder identity. That open fails with a
template verdict naming what differed, nothing appears at the project's path,
and the template is moved aside. Any other failure of that database start (a
crash, a deadline, a lost reply, or a copy made for a different Kuru build)
fails the open the same way but leaves the template in place. Either way the
unready copy is preserved under `memory/interrupted/`: at once when the
failure came after its database was serving (the shape check, validation or
marking it ready), and otherwise by the next open of the project, before it
starts anything and without starting the copy's database. That next open then
creates the project again: from the template when it is still in place, or by
building a new one when it was moved aside.

A failure of the template build that a first launch runs (its database, its
own checks, or saving its result), or of copying the project from the template
it just built, also fails that open, with that error; opening again tries
again. A partial copy is preserved under `memory/interrupted/` without starting
a database. Only a copy that finds the new template's own bytes differ from its
manifest moves that template aside, and the next new project builds it again;
any other such failure moves no template aside.
Kuru never retries inside the same open, so the schema steps never run twice
in one open.

The template lives beside the engine it was built with, in the engine cache
(`tools/dolt` in the data directory, or `memory.cache_dir`):
`<cache>/<engine version>/templates/<key>/`. It is the `data/` directory of a
store that Kuru built once, under a fixed placeholder identity, by running the
real schema steps on one database start. It holds the schema, the migration
receipts and that placeholder identity only: no project data, no identity
record, no credentials, no database configuration or home directory. Every
project that shares the cache can therefore share it, and purging a project
(`kuru memory purge`) does not touch it.

The key in its name covers exactly what decides a fresh store's bytes: the
template format, the pinned engine version and this platform's engine digest,
the schema versions and every schema step, the format of the migration
publication records, and the statements and settings that create a store. A
release that changes any of them uses a new key and builds a new template once;
old templates stay, as old engine versions do. After the update to schema 16,
the first new project builds the template once, running every schema step once.
Nothing removes a template or its lock file during ordinary use.

A template is built only by the holder of its key's exclusive lock, and is
published only after its database validates, its shape matches exactly the
schema, receipts and placeholder identity the schema steps produce, and a scan
of its files finds none of the build directory's path, the build's database
credentials or the host name. The shape check also reads every commit on
`main` and on the usage branch: the engine's own first commit under its fixed
system account, then Kuru's commits under Kuru's fixed author with the
messages the schema steps write. That scan sees literal bytes only (the engine
compresses its storage), so the shape check, which reads the database itself,
is the guarantee and the scan an extra precaution; it is what rules out a
recorded host or operating-system user name. The scan skips host names
shorter than four characters, and does not look for the user name at all,
because such short sequences occur by chance in compressed files and would
refuse sound builds. A build whose scan finds anything is refused and its
capture is removed at once. Copying a template checks
every file's size and digest against its manifest and refuses links. A
template is moved aside as `.rejected-<key>-<id>` only when a check of its own
bytes fails; an engine, I/O, lock or deadline failure leaves it in place. No
caller ever waits for another process's build: a busy template means building
the store without one.

A build's own working store (`.build-<key>-<id>/`, which holds the build's
private identity record and its database credentials) is removed once its
template is captured. If that removal fails, or a builder stops before it,
the next holder of the key's exclusive lock removes it, without waiting for an
engine that has not yet stopped: the next build, or the next quarantine of
that key's template. Until then it stays in the cache directory, which is
private to your user.

A template directory Kuru cannot read, for example one whose permissions are
no longer private to your user, is an I/O failure rather than a verdict
against its bytes, so it is never moved aside. Each new project is then
built without it, with a warning, until the directory is fixed. To recover, delete `<cache>/<engine version>/templates/<key>/` while
no Kuru process is running; the next new project builds it again. On Windows
the same `templates/` directory also holds a small `lifecycles/` lease file per
build; like the key lock files, these are permanent and go only with the cache
directory.

## Template-born stores

A copied store records the template it came from in its private identity
record (`identity.json`, field `template`). A store created directly or by
import has no such field and keeps its identity record byte-for-byte. The
copy's first database start adopts it once: it checks that `main` and the
usage branch each still hold only the template's fixed placeholder identity
with clean working sets, then rewrites that row to the project's own identity
with one commit on the usage branch and one on `main`, and creates new
database credentials. Copies of one machine's template share only its schema
history (the schema initialization and migration commits under the
placeholder identity), never project data or credentials; each project's own
history starts at its adoption commits, and its initial revision is the `main`
adoption commit. Before the copy is marked ready, Kuru validates it and checks
that it holds nothing but the expected branches, commits, schema and identity.

A copy whose bytes differ from what this build expects is refused with a
distinct template verdict; an engine, SQL, I/O or deadline failure, or a copy
made for a different Kuru build, is an ordinary error. Either way the unready
copy is never placed at the project's active path and is never activated: a
failure after its database was serving preserves it under `memory/interrupted/`
at once, and one before leaves it in its staging directory for the next open.
If a crash or such a failure interrupts a copy before or during adoption, the
next open moves it under `memory/interrupted/` without starting its database
and creates the store afresh; a copy already marked ready is activated like
any completed stage. A copy is compared with the Kuru build only before
adoption, so an adopted store keeps opening under later releases. A release
without this support fails closed on a template-born store's identity record
rather than misreading it.

## Dream revisions and undo

Dreams use an isolated candidate branch. Their notes, histories, reports and
topology changes become active together after validation. A candidate based on an
outdated live revision cannot overwrite newer conversations. Undo records a new
revision restoring prior membership, while preserving later chats and preferences.

Where a roster requires a public origin, only an explicit `/dream` can
propose a new position. Two active speakers must have quoted the same
proposal in replies to different requests in the current session. This
is evidence of recurrence, without implying agreement. The check uses the
proposer's latest 16 public records, excluding inherited or unfinished
replies, private drafts and turns with added input. In `/dreams` the label
and role appear apart from the original speaker and public reply references.
Review a pending addition from its original session. If a source is no
longer in that window, acceptance stops. You can still reject the checked
candidate. After two recent examples, ask for another dream. A changed
candidate record prevents both decisions.

The new position gets the quotation and references as attributed context
while its notes, public transcript and source identities remain available.
No other part's private history is transferred. Undo archives the position.
Use `/units restore ID` to bring the same position and origin back. Changing
the name, case or spacing cannot create another copy.

Current writable branches retain compact internal operation receipts for exact
lost-reply reconciliation. Historical schema-1-through-4 branches keep their
older receipt shape. Kuru reclaims a dream candidate only after its promotion
or explicit abandonment is durably resolved. Unresolved candidates,
conversations, notes and reachable Dolt revisions do not expire automatically.
Cancelling a candidate read lets its already-sent bounded exchange finish on
the same connection before abandonment or session close. A lost transport still
requires exact candidate inspection or typed outcome recovery; cancellation does
not authorize reconnecting or replaying a private write.
The bundled engine performs bounded, growth-triggered storage maintenance while
Kuru owns it, but retained history can continue to grow. This maintenance is not
secure erasure. If a private install stage cannot be removed after the engine is
published and verified, Kuru keeps that stage with a receipt. The next open that
takes the installation lock tries once to remove each receipted stage before
doing anything else under the lock. An open that finds the engine already
installed never waits for that lock: if another copy of Kuru holds it, the open
leaves the stage for a later one, and if the lock cannot be taken at all, it says
so in diagnostics. When a removal is refused again, the stage and its receipt
stay, and the receipt records how many sweeps were refused and the last refusal:
its cause, its native error, the file or folder inside the stage that refused,
and, on Windows, whether the process object of the engine's version probe was
still open at that moment. The receipt records the same facts for the stage's
first refusal, with the probe's process ID and start time, or why those could
not be read. Receipts stay in a
private folder and are never shown to a model or written to memory. Once a sweep has collected
the last receipt, it removes the empty receipts folder too, in one attempt; a
refused attempt is reported to diagnostics and left for the next sweep.
Leftover stages are counted, and a sweep that leaves at least a small
cap of them behind is reported to diagnostics. An installation that stops before
publishing, after an error or a cancelled open, is handled the same way: a stage
it cannot remove is receipted as unpublished and reported to diagnostics, and the
receipt and diagnostic name the stage. An error the installation itself returns
names it too; a cancelled open returns none, and an internal failure such as a
crashed worker may not. Kuru records a retained stage before it releases the
installation lock, so another installer never finds an unrecorded one. A failed activation instead keeps its stage
deliberately as evidence and names it in the error. No stage whose removal is
still uncertain is deleted. If even the receipt cannot be written, diagnostics
say so, as does a notice on standard error when an inspection command's own open
published the engine: "Kuru could not remove some leftover setup files from the
tools folder of its data directory, and will not retry. Remove them by hand when
no copy of Kuru is running." (with `memory.cache_dir` set it names that folder
instead). That stage is never collected automatically and has to be removed by
hand.

## Project protection

The default is unsealed. Set `memory.seal_new = true` in the user file
to protect new project stores, including SQLite imports, with keys held
by the OS credential service. Existing projects retain their original
format until you explicitly choose `kuru memory seal --yes` with every
session of that shared project stopped. Kuru warns before the conversion.
Once it validates and publishes the sealed project, it removes the original.
Keep all project directories if interrupted and retry the explicit command.
If Kuru reports an unverified staging directory, preserve and inspect that
copy before retrying. A Unix remount can change the device number. Recovery
still checks both directories against the current parent volume and the
recorded project before it resumes.
See [schema upgrades](#schema-upgrades) for revision mapping, rollback,
predecessor cleanup and recovery of the original on an uncertain publication.

Save the recovery key shown at the first seal in a data directory.
Type `saved` at the terminal to acknowledge it. This step is separate
from conversion permission. An unattended first seal stops without a
store. Later projects can reuse the confirmed key without a prompt.
Losing both the recovery key and its OS credential loses access.
If key storage is unavailable, new sealing stops. Unsealed projects
still open. Unlock or authorize the native credential service after a
denial. With a missing or inaccessible entry, use
`kuru --recover-memory`, `kuru --recover-memory memory verify PATH` or
`kuru --recover-memory memory restore PATH` for the selected project.
The terminal prompt hides input. A wrong key cannot open the store.
If you press Ctrl+C while Kuru opens the project after the prompt, it
waits for startup and cleanup to finish before exiting with status 130.

Restore into an absent target and add `--remap-project` for a changed
canonical workspace. Restores keep the source protection and require
the original key, even in a fresh data directory. To recover a private
copy of the whole data directory taken with the owners stopped, retain
all files and the original project path. Open with `--recover-memory`.
This unlocks the selected operation without changing the keychain.
The original directory key survives individual project purges.

The owner encrypts text before writing SQL values in the project store
under `memory/<project-hash>/`. It protects messages, private history,
notes, saved prompts, summaries, session labels, part display names,
tool journals, derived records, retained revisions and dream candidates
in that database and subsequent native backups. It unwraps a distinct
store key using the source directory key. Search evaluates opened
records in the owner without writing a plaintext search index.
Doctor reads protection metadata without requesting a key or opening
a cold database.

Store, key, actor and record identifiers, namespaces, kinds, times,
sizes and revision links stay readable. Readable exports, earlier
backups, copies you kept and preserved SQLite input and snapshots
remain outside protection. Personal memory, other projects, credentials,
diagnostics, file checkpoints and engine and tool caches are separate.
Protect screen and terminal logs too. Sealing does not contain processes
running as you, including approved shells, and never promises secure
erasure.

## Backup and recovery

Revision history shares the database's disk. Create a restorable native image
at an absent destination outside the source store:

```sh
kuru memory backup /private/backups/project
kuru memory verify /private/backups/project
```

Backup captures one native dataset root while other sessions may continue
writing. It retains reachable history, native refs and candidates, branch staged
and working values, sessions, journals, private summaries and the usage ledger.
The image contains private memory; protect it as carefully as the live store.
Credentials, workspace-trust grants, live driver claims, service endpoints and
runtime caches are excluded. Verification restores a separate private image and
checks its native graph, refs, supported schemas and stored values. Inventory and
hash checks alone are insufficient.

A slow backup can take longer than four hours while work advances. During
copy and validation, Kuru watches for four hours without checked progress,
including changes in the size of the private copy, native output and
completed SQL work. The attached service also reports progress while hashing
the captured image. These signals contain no memory contents.

If the connection fails before publication, the owner cancels the operation
and retains its private stage through cleanup. If the final reply goes missing
after publication, run `kuru memory verify PATH` on that destination to check
the result. Kuru never automatically replays the backup.

Restore into an absent memory target. For the same canonical workspace, select a
separate data directory; for another workspace, explicitly select remapping:

```sh
kuru --data-dir /private/restored-state memory restore /private/backups/project
kuru --data-dir /private/remapped-state memory restore /private/backups/project --remap-project
```

Restore takes exclusive maintenance ownership and refuses a target that already
exists or remains in use. It checks the original image before preparing the
private target and running released migrations. Dirty main and usage branches
become writable through appended native snapshots of their distinct staged and
working values; their active heads advance, while original heads and captured
root coordinates remain in history and restore provenance. Other native refs
are retained. The backup itself is unchanged.

The target receives fresh service identity and credentials. Its checked history
namespace preserves existing sessions and private memory, without transferring
source workspace trust or live claim authority. Keep the backup until you have
checked the restored sessions and memory status. Ctrl-C requests cancellation
and awaits the same owned operation's settlement. If publication already
completed, Kuru reports its result; an uncertain unpublished stage remains named
for inspection and is not automatically deleted or retried. Do not copy or
replace a live `.dolt` directory or remove a held lockfile.

Kuru's private service releases its owned sidecar after its lifetime pipe closes,
including after a service crash, and a successor waits for exact reap before
election. If startup reports a held lifecycle lock, wait for the owner to finish.
An unknown PID or occupied port never authorizes automatic termination.
Preserve a failed store and its logs before investigating; do not remove a held
lockfile or replace the directory while a process is using it.

Inspection commands attach read-only to an active memory service. Without one,
they use an explicitly local read-only open and never elect an owner. An
inspection that meets a service that is still shutting down waits, within
`memory.startup_timeout_secs`, until that service has reaped its engine and
released its owner lock, then opens locally; it does not read through the
retiring service's engine. Normal
runtime command exit awaits attachment cleanup, including when the command
reports an error. The service may still be finishing accepted work and reaping
Dolt after the command exits.
Migration, recovery, purge, and other maintenance use explicit quiescence gates
and hold the lifecycle lock through directory activation, so an active database
cannot be moved underneath another process. Maintenance waits for election,
then for the owner to release its lock. Each wait uses the longer of
`memory.startup_timeout_secs` and the allowance for an unchanged lock
(about 32 seconds). A verified acceptance of retirement starts a fresh
interval to observe actual release. A busy service with active clients
can refuse maintenance sooner. A service that keeps releasing connections
may still be shutting down when a separate command stops waiting for its
lock. Let it finish before retrying.

Within Kuru, dropping or explicitly closing a managed memory view releases that
client attachment; it never abandons a candidate or kills the shared owner. If a
write reply is interrupted, Kuru checks the durable typed receipt before
proceeding; reconnect alone never turns uncertainty into success or replays the
write. Kuru answers from the durable receipt as soon as it exists, and
otherwise waits for the interrupted write to finish, within the existing
operation deadline.

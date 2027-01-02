# Sessions & dreaming

A session is a conversation. Starting Kuru normally creates a new one while retaining the project's parts, durable memories, and saved model, effort, and framework choices.

## Resume a conversation

On the welcome screen, click a recent conversation to resume it without losing your draft. When there's room, Kuru shows up to three active conversations from this checkout, with their framework, a short public prompt preview and the prompt's UTC time when available. Type `/sessions` to browse the full list.

If a session is in use or a retry is refused, check the
[session troubleshooting steps](../guide/troubleshooting#a-session-is-busy-or-a-retry-is-refused).

Run `kuru sessions` to find a session ID. Use `--resume` with that ID or `--continue` for the latest conversation.

<!-- @include: ../guide/everyday-use.md#launch-options -->

<!-- kuru-provider -->

```sh
kuru --resume SESSION_ID
```

<!-- kuru-provider-follow -->

```sh
kuru --continue
```

Session listing does not create a session. Resuming restores the chosen transcript and its framework, even when a different `--mode` was supplied. It does not change the remembered framework for future fresh conversations.
`--continue` chooses the latest nonremoved session started in the directory
you opened. It uses durable catalog order. If there is no match, use
`kuru sessions` to see the project's other sessions. A fresh process asks
again for session-only tool permissions.

### Sessions in Git worktrees

[Linked worktrees share memory](./memory.md#project-scope). Each session
keeps its own checkout for tools, configuration, instructions, workspace
trust, permission grants and file checkpoints. Earlier sessions without a
recorded checkout belong to the project's original directory.

The session list and picker name each checkout. A moved checkout keeps
its sessions when its physical identity and Git records still match. If
the checkout is unavailable, you can still export the conversation or
fork it into the directory you opened. Kuru refuses to resume it on
different files.

When you resume from another checkout, Kuru shows where tools will run.
It checks the destination's configuration and trust separately. Explicit
command-line settings still apply. A one-time trust choice stays with
its original directory. Before a headless resume, review any destination
claims with `kuru -C DESTINATION trust approve`.

If a switch fails, the terminal keeps your original session. When it
succeeds, unsent text returns to the draft and queued commands stay
withdrawn.

If your worktree has [earlier separate memory](./memory.md#earlier-worktree-stores),
use `kuru sessions --separate-store DIRECTORY` to list that catalog.

## Manage and export sessions

```sh
kuru sessions rename SESSION_ID "New label"
kuru sessions remove SESSION_ID
kuru sessions restore SESSION_ID
kuru sessions fork SESSION_ID SETTLED_NODE_ID --label "New branch"
kuru sessions export SESSION_ID --format markdown --output transcript.md
kuru sessions export SESSION_ID --format jsonl --output transcript.jsonl
```

Removal hides a session from ordinary listing and resume. Restoration returns
the same ID, transcript and mode; neither action deletes project memory or
revision history. `kuru sessions` reports each session's latest settled
`head_node_id`. Both `/resume` and `/sessions` open the same picker. Type part
of a label or ID to filter, then press ↵ to resume the selected conversation.
You can still use `/resume SESSION_ID` directly.

To fork, press Ctrl+F on a session. Each settled turn shows its speaker and
words from the public conversation. Use Page Down for older turns. Press ↵
on a turn, type a name and press ↵ again. Esc restores your draft. Leaving
the name blank or omitting `--label` on the CLI gives the fork a name that
identifies its source.

Forking through a completed or terminally interrupted turn copies the public
prefix into a new session. Pending turns cannot be boundaries. Parent and fork
then grow independently, but both continue using current shared project memory;
forking does not rewind private memory or topology.

Session export contains one public transcript in chronological order, with typed
content, settlement, speaker and fork provenance. Markdown is the default;
JSONL has a manifest followed by one record per line. Without `--output`, it
prints to stdout. A selected existing output can be replaced after an identity
check. Private actor and relationship histories, reasoning summaries, notes and
candidate branches stay outside this export. Use `kuru memory export` for the
full current-memory snapshot. Historical rows without proven speaker or turn
identity show unknown values; Kuru does not guess from current topology.

Each listing, export and set of boundary pages uses one committed revision,
even if another conversation is changing. Reopen the picker to see new turns.
Session lists display names on one line and show `Untitled` for an empty
label. The original label remains in the exported session record.

You can run several Kuru instances in one project. Each ordinary fresh invocation
creates a separate conversation, and those conversations share one memory owner.
Only one instance can drive a given session. `--resume` and `--continue` refuse a
session that is already driven; `--continue` does not silently select an older
conversation instead. Refusal happens before provider setup and private context
loading. Session listings and the terminal picker show safe live presence when
attached to that owner; standalone inspection reports presence as unknown.

Changing the selected conversation checks the captured catalog and transfers
ownership together. A definite refusal keeps the previous conversation usable.
If the reply is lost, Kuru fences new work until it can recover that exact
selection; it does not guess which conversation won. Another instance cannot
remove a driven session or change its label or fork it on that driver's behalf.

Normal close and process exit release only that instance's connection-bound
presence. The last client leaving causes the memory owner to stop and reap its
database; no idle timer controls retirement. Locally owned work that is still
being cleaned up keeps its native session barrier even if live presence has
already disappeared. Such a session reports draining ownership rather than
becoming available prematurely.

If the memory owner is lost, Kuru cancels admitted local work and refuses new
dispatch. Once actual cleanup finishes, explicitly use `/resume CURRENT_ID` or
select that session in the picker to reopen the same existing store and acquire
fresh ownership. An unresolved selection requires its exact outcome; if that
outcome is unavailable, quit and restart rather than forcing ownership. Accepted
external requests can remain uncertain: cancellation and process death do not
promise rollback or prove that a remote operation stopped.

Parts and relationships are shared by the project's sessions in each framework.
Modeled-state reports are saved per identity, with the last accepted report for
that identity winning. Focus is saved with its own session. If that identity is
retired, its session clears the focus when it next loads current membership;
another session's focus is unchanged. Archived parts and their reports remain
available for inspection.

When Kuru chooses a speaker automatically, it compares reports made during
this turn. Stored reports remain available for inspection. They never decide a
later turn on their own. An explicit target has priority. The
[framework](./frameworks.md#who-speaks) decides how to use an active focus
and how to settle ties. In IFS, focus can break a tie at the highest
current score. Without a bid, authored order decides.
The trace shows the reason for each selection and the score when one exists.

To resume from a script, run one turn in the saved session.

<!-- kuru-provider-follow -->

```sh
kuru --resume SESSION_ID run "Continue from our last turn."
```

## Share a selection with a person

Use `kuru sessions share` to prepare a document for a professional or
another person you choose. It prints the selection for you to review first.
Nothing is sent. The saved HTML opens and prints in a browser offline.

```sh
kuru sessions
kuru sessions share SESSION_ID --output conversation.html
```

Each conversation passage has an ID in square brackets in the preview.
Copy the ID without the brackets to omit those words. You can also select
whole UTC days. Both dates are inclusive and either can stand alone.
Later replies use the original turn's time. Older messages show as undated
and drop out when you set a date range. A channel message is labelled
with the service, such as **Person via telegram**. This selection leaves
out the conversation ID. Review the words themselves for identifying details.

```sh
kuru sessions share SESSION_ID --from 2026-01-01 --through 2026-01-31 \
  --omit PASSAGE_ID --output january.html
```

To include a note, use `kuru --mode MODE memory notes OWNER_ID` for
the session's mode. Copy the exact part or relationship ID and the
sequence of the note you want. Repeat `--note` or `--omit` as needed.
Notes are individual choices and can come from outside the date range.

```sh
kuru sessions share SESSION_ID --note OWNER_ID:SEQUENCE --output conversation.html
```

Read the preview, including the list of omissions at the end. Check other
passages for quotes or references to anything you removed. To save, use
the confirmation command at the end of that preview in the same directory.
It keeps your selected [local user](./data-privacy#local-user-profiles)
even if your default changes. Kuru does not add the username to the document.
Use a new filename. If the selection, destination or committed revision has
changed, preview it again. A relative path starts at the project directory.

The file includes the chosen public text, its speakers and admission times
where known, plus your selected ordinary project notes in full. Numbered
authors use names or relationship types from that revision. Numbers
distinguish authors who share a name. Other entries keep their recorded
names or IDs where available. The final section gives the committed
revision and counts of included and omitted
material. Display controls are replaced. The document omits attachments,
shell records, pending work, internal reasoning, private histories, state
reports, mode records, withheld notes and unpromoted changes. Personal
and parent stores are excluded. You can select a visible dream episode's
wording. Its source history stays private. You cannot select a digest or
an original that the current mode has replaced with a digest. For notes in an authored mode, use its session's original
checkout with the current mode files reviewed.

The preview and HTML may contain sensitive text. Keep both private until
you decide to share them. The file is unencrypted, even for sealed memory.
Kuru's parts and relationships are computational interpretations and their
words do not constitute a clinical assessment.

## Inspect private worker transcripts

If a part [delegated a task](../reference/tools#temporary-workers), enter
`/workers` when the session is idle. This works after you resume the
conversation, too. Select a worker and press Enter to see its brief,
the part that started it and any parent worker. Use ↑ and ↓ to move
between replies, tool calls and results. Page Up and Page Down scroll a
long entry. Press ← to return to the list, → for the next page when
available, or Esc to close.

Each page groups workers by turn ID and lists them in start order within
each turn. A turn can span pages. The panel keeps the revision you opened. Reopen it to refresh. An
**unconfirmed** outcome means Kuru has no final receipt. Inspect any
effects before repeating work.

For a private copy, list the worker IDs for one session and select one.
Choose a new file in a directory you trust. The JSON can contain sensitive
tool arguments and output.

```sh
kuru sessions workers SESSION_ID
kuru sessions worker-export SESSION_ID WORKER_ID --output private-worker.json
```

The list contains metadata only. An ordinary session export or fork omits
these transcripts. Removing a session keeps them under the original ID.
Purging the project deletes the stored originals. Copies you saved remain.

## Retry the last submitted turn

Each new local CLI or terminal submission receives its own turn ID. Scripted
callers can supply one explicitly:

<!-- kuru-provider-follow -->

```sh
kuru --resume SESSION_ID run "Continue from our last turn." --turn-id TURN_ID
```

The terminal command `/retry` uses the session's single durably retained last
submission. It binds the ID, prompt, target and any attachment or output
schema fingerprints. If that turn already completed,
Kuru reuses the stored result with no provider or tool call and adds no duplicate
user/answer pair. A retry interrupted before possible dispatch may safely finish
under the same ID. For an unfinished checked answer, use `kuru run` with
the same `--output-schema` and `--turn-id` so Kuru can check it.
If external work may have been dispatched, Kuru refuses the
retry; entering another prompt creates new work. There is no automatic retry or
arbitrary journal browser.

When an admitted turn settles without an answer, Kuru stores the fixed marker
`Turn interrupted; no completed answer was committed.` It remains visible after
later turns and resume, while staying outside provider conversation context. The
marker does not say whether external work occurred or was rolled back. If the
completed-answer checkpoint wins a cancellation race, the answer appears and no
interruption marker is added.

The turn journal retains every admitted turn without expiry so completed results
remain available for exact retry. Its storage grows in proportion to turns and
intentionally retains some completed-result data also represented in the
assistant transcript. This durable semantic history is separate from the bounded
operational diagnostics ring.

## Inspect parts during a session

Use `/parts` or Ctrl+P to inspect the current pool. Tab opens
`/relationships`. Select one with ↑ or ↓ and press **a** to see who proposed
it and which session each activation came from. The session shown beside
a record can differ from your current session. Press Esc to return to the
same draft. These views stay out of the public transcript and export.

## Dreaming

Dreaming consolidates memory and considers changes to membership. Parts propose changes using their own context; the runtime validates the proposals.

- Additions must fit the `max_parts` limit.
- Retirements must preserve at least one active member of each role.
- Retired parts are archived with their memory intact.
- Saved prior membership makes the latest accepted membership change reversible.

Kuru checks new names and instructions after any hook rewrite. A name that
looks like a person, a runtime notice, a relationship or an existing peer can
be refused. Hidden characters, copied runtime headings, orders to override
the person or project instructions, and claims of control over peers, tool
permissions, budgets or private memories also trigger checks.

The dream report names the rule and the affected proposal. Other proposals and
summaries can still succeed. These checks catch specific wording and may miss
paraphrases. They leave existing parts unchanged and do not replace runtime
permissions. In the transcript, `● you` marks your messages. A diamond (`◆`)
marks peer and relationship replies, even if an older name resembles a notice.

Run a dream in the terminal with `/dream`, or target a saved session:

<!-- kuru-provider -->

```sh
kuru --resume SESSION_ID dream
```

To reverse the latest eligible dream, run this separately.

```sh
kuru --resume SESSION_ID undo-dream
```

Open `/dreams` to read the current mode's published changes, including
dreams from other sessions. It shows new and retired parts, stage movements,
learned values and their causes, refusal reasons and summary counts. Kuru tries to publish each dream as
soon as it validates, including periodic, exit and headless dreams.

Only the latest dream that changed membership, stages or learned values can be undone.
`/undo-dream` opens a confirmation if that change is on the first page.
If recent dreams only added summaries, use → to find the **can undo**
marker and press **u** on that change to open the same confirmation.
F2 restores membership, stages and learned values, keeping summaries, later conversations
and tool effects. Esc cancels. The direct CLI command above runs immediately.

Use Tab in `/dreams` to inspect a dream left open after interruption or
conflict. Only a verified complete proposal can be accepted or rejected.
Use the [review controls](../reference/commands) and check the
[effects on memory](./memory#dream-review) before acting.

Every dream reads membership from its isolated Dolt candidate before inference. Its histories, summaries and proposed membership become active together after validation. Dream writes leave session focus and modeled-state reports unchanged. Cancellation before promotion leaves live memory unchanged. An accepted promotion may finish after cancellation; Kuru reconciles its result before further work. Dream writers are serialized within the project. New conversations and reports are retained when live memory advances: Kuru merges the captured live revision into the private candidate, then promotes only its exact checked result. If both sides changed membership, the candidate remains open for explicit resolution, including when their membership values match. This never repeats proposal inference. An outdated candidate cannot overwrite later conversations. Undo adds a compensating revision while preserving chats, modeled-state reports and preferences written afterward. Inspect revisions with `/memory-history` or `kuru memory history`.

Dreaming uses provider calls and can add to the cost of a session.

A turn's answer is durable before periodic dreaming starts. Its returned event
trace ends at that response; later dream events remain visible as maintenance
activity and cannot suppress the answer. An exit dream can keep working
after the shell returns. It has no overall time limit. Completion, cancellation
and provider failure all trigger actor, tool and memory cleanup.

## Choose the triggers

If a closing session still appears busy, see
[session ownership](../guide/troubleshooting#a-session-is-busy-or-a-retry-is-refused).

Three triggers share the same validation path:

| Trigger     | Control                         | Default              |
| ----------- | ------------------------------- | -------------------- |
| Explicit    | `/dream` or the `dream` command | Available on request |
| Periodic    | `dream_every`                   | Every 8 turns        |
| Session end | `dream_on_exit`                 | Enabled              |

Set `dream_every = 0` to disable periodic dreaming and `dream_on_exit = false` to disable the exit trigger. These settings are independent. For one invocation, disable both automatic triggers with:

<!-- kuru-provider-follow -->

```sh
kuru --no-dream
```

Explicit dreaming remains available. After normal quit with completed work
or a successful new scripted turn, Kuru hands the exit dream to a separate
Kuru process. The shell returns once the worker has claimed the session.
The worker keeps that session busy and uses its captured provider and
workspace without asking for approvals. A repeated completed turn ID starts
no new dream.

The closing notice on stderr includes the exact `kuru cancel-dream ID`
command. Run it as the same user on the same machine to stop that dream
and wait for cleanup. After an interruption, check `kuru memory history`
for published changes and `kuru memory candidates` for retained work.

## Script a turn

<!-- @include: ../guide/everyday-use.md#script-review -->

Choose a live example for plain text or JSON.

<!-- kuru-provider -->

```sh
kuru --mode jungian run "What could go wrong with a database migration?"
```

<!-- kuru-provider-follow -->

```sh
kuru run "List three checks before a migration." --json
```

JSON output includes the session, speaker, response text, relationship, token
counts, compatibility `limited` status, explicit `limit_reasons`,
`response_outcome`, and the projected event trace. New results distinguish
`tool-calls` and `peer-rounds` from an `empty` response. Delegation can also
reach `handoff-share`, `worker-fan-out` or `worker-requests`. Nested workers
can reach `worker-depth`. A full transcript reports `worker-transcript`. An older
limited result with no stored cause reports `legacy-unspecified`.

The [configuration reference](/reference/configuration) describes the budgets and where these settings are stored.

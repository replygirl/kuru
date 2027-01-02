# Using Kuru

[Install Kuru](install.md) and open a terminal in the directory where you
want to work. For the default ChatGPT subscription provider (`codex`),
complete the browser sign-in and launch Kuru.

```sh
kuru login
kuru
```

Ask a question in Kuru. When it finishes replying, use `/drivers` or
`/parts` to explore who answered. Use `/quit` to exit. From the same
directory, run `kuru --continue` to return to the latest conversation.

[Choose another provider](https://replygirl.github.io/kuru/guide/first-conversation#connect-a-provider)
for the OpenAI API, Anthropic Messages or a named Chat Completions server.
Repeat `--provider NAME --model MODEL_ID` before the subcommand for each
live invocation unless you [save the settings](configuration.md).
The composer shows the selected model and effort. Use `kuru models` to see
the configured provider's catalog or `/login` to sign in inside Kuru.

To explore the interface offline without credentials, run `kuru --provider demo`.
It gives fixed replies. Kuru includes the verified Dolt engine, so even the
first offline conversation works with an empty cache. See [memory storage](memory.md).

Use `kuru config set model MODEL_ID` to pin a model in the untracked local
configuration. To share a mode with the project, use
`kuru config set mode ifs --project`. See [saving choices in a file](configuration.md#saving-choices-in-a-file)
for precedence and resetting effort. Inside the terminal, `/config` inspects
the launch settings. `/config set model MODEL_ID` saves and switches the
current model while idle.

## Choose a local user

Use `kuru profiles` to check which user and directories are active. Existing
installations keep their original data as `default`. `kuru --profile robin`
chooses a separate local user once. `kuru profiles use robin` remembers that
choice until you choose another, such as `kuru profiles use default`.
The terminal's User label and `/status` identify the local user. The Profile
label refers to the conversation style chosen with `/profile`.

Keep the same profile and data directory when following instructions to
approve a workspace, sign in or manage memory. If a suggested command ends
in `--data-dir`, supply the same base directory as its final argument.
Kuru omits the private path from the hint.

Each user has separate sign-in, settings, grants, trust, sessions, forks and
project and personal memory. This includes [MCP logins](protocols.md#mcp-authorization).
A running terminal retains its choice across workspace changes.
Anyone using the same operating system account
can select any user and open files. Use separate operating system accounts
if you need access control. See [local user profiles](../apps/kuru-docs/concepts/data-privacy.md#local-user-profiles).

## Terminal controls

| Control | Action |
| --- | --- |
| Enter (↵) | Accept a selection, send while idle, add to a running turn or queue during other work |
| `!command` while idle | Run your command with Enter on Unix or F9 on Windows |
| F9 during work | Queue an ordinary prompt for a later turn |
| `@` at the start of a word | Find a project file or directory |
| F10 in file suggestions | Include or hide ignored entries |
| Alt+J / Alt+K | Select the next / previous waiting entry |
| Alt+D / Alt+E | Discard the selected entry / return it for editing |
| Alt+Enter | Insert a newline |
| Alt+V | Start or finish dictation after choosing a [voice source](#dictate-or-read-aloud) |
| Ctrl or Alt with Left / Right | Move by word. Alt+B and Alt+F also work |
| Ctrl or Alt with Backspace / Delete | Erase one word backward / forward |
| Shift with movement | Select draft text across wrapped rows and lines |
| Alt+Y / Ctrl+X with selected text | Copy / cut to the terminal clipboard |
| Ctrl+Z / Ctrl+Y | Undo / redo grouped draft edits |
| Ctrl+Q during an exercise or procedure | Leave the displayed activity, including during a turn or from a picker |
| Ctrl+O while idle | Edit the whole draft in your external editor and return without submitting |
| Up at the first row while idle | Browse submitted prompts, with this session first |
| Ctrl+R in the composer | Search this project's submitted prompts, including earlier runs |
| F1 or `/theme [NAME]` | Preview themes or apply a named palette for this run |
| F2 / F3 / F4 | Select model / effort / framework |
| F5 or `/permissions` | Inspect grants, change Auto or Explicit review, and check recent decisions |
| 1 / 2 / 3 / 4 (or Alt+1–4) | Answer a tool prompt: once / session / always / deny |
| Type / paste in a picker | Filter the available choices |
| Escape | Close suggestions or a picker, then cancel active work |
| Ctrl+C | Cancel active work; quit while idle |
| Page Up / Page Down | Scroll the transcript |
| Ctrl+Page Down or ↓ Latest | Jump back to the newest message and follow new output |
| Alt+8 | Expand or collapse the selected or last visible long prompt |
| Up / Down in suggestions | Move the highlight without editing |
| Tab / Shift+Tab | Fill or cycle commands and local argument values |
| `/help` | Show commands |
| `/jobs [ID\|stop ID]` | [List, read or stop background commands](interface.md#background-commands) |
| `/auth` | Check local ChatGPT status and review sharing this project's context |
| `/login [--device\|--no-browser]` | Sign in to ChatGPT without leaving the session |
| `/logout` | Sign out of ChatGPT across Kuru processes using this data directory |
| `/clear` | Clear this terminal's visible conversation while retaining stored history and session identity |
| `/new` | Start a new public session using the current project memory |
| `/resume`, `/sessions` | Open the session picker. ↵ resumes, Delete removes, Ctrl+R restores, Ctrl+L renames, and Ctrl+F opens settled fork boundaries |
| `/resume SESSION_ID` | Resume one exact active session |
| `/export PATH` | Export the current public session as Markdown |
| `/clients [allow\|revoke ID]` | Show this session’s ID, connected clients and shared queue, or change one client’s input access |
| `/status` | Show local session, project, memory directory, selections, turns, and known usage without a provider call |
| `/tools` | Inspect filtered tools and disabled/live/stale/degraded MCP aliases without a provider call |
| `/mcp login [--device\|--no-browser] ALIAS` | Sign in to one OAuth-enabled MCP alias |
| `/mcp status ALIAS` | Inspect redacted local MCP authorization and availability state |
| `/mcp logout ALIAS` | Delete the local credential and report remote revocation separately |
| `/parts` or Ctrl+P | Inspect roles, activity and last modeled reports, including archived parts |
| `/relationships [ID]` | Inspect relationship members, activations, history and notes |
| `/drivers [NUMBER]` | Inspect what shaped a reply |
| `/face [ID wear\|drop\|identify]` | Inspect or change a declared face |
| `/observe` | Ask the configured observer about the last reply |
| `/condition` | Inspect the modeled condition, frame and pace |
| `/condition signal NAME VALUE CONFIDENCE` | Supply a declared signal while idle |
| `/condition frame NAME` | Choose an available frame while idle |
| `/condition reset` | Clear supplied signals and restore the initial frame in the current scope |
| `/units` | Inspect standing and manage membership changes |
| `/workers` | Inspect private worker transcripts in this session |
| `/profile [NAME]` | List conversation profiles or choose one for the next turn |
| `/exercise [NAME]` | List available exercises or opt into one in this session |
| `/exercise exit` | Leave the exercise and cancel any running turn |
| `/procedure [stop]` | Show or stop a mode's shared internal work |
| `/mode ifs` | Change the current framework by name or exact file ID, including a [combination](../apps/kuru-docs/reference/authored-modes.md#combine-modes) such as `@combined` |
| `/modes [NAME]` | Inspect the mode catalog or one declaration and its defaults |
| `/model [@PART] [MODEL_ID]` | Pick a model and its advertised default effort |
| `/effort [@PART] [LEVEL]` | Pick provider reasoning effort |
| `/focus NAME_OR_ID` | Focus a part or relationship under the mode's rules |
| `/focus auto` | Return to contextual speaker selection |
| `/relate KIND ID,ID` | Activate an admitted relationship, for example `/relate alliance ID,ID` |
| `/memory NAME_OR_ID` | Inspect an identity's stored memory |
| `/notes NAME_OR_ID` or Ctrl+N | Inspect notes. Select with ↑↓, press e to edit or f to forget, then F2 to confirm. Esc backs out |
| `/memory-candidates [CURSOR]` | List one bounded page of retained dream candidate refs |
| `/memory-candidate-status BRANCH` | Recheck one exact retained candidate ref |
| `/memory-candidate-abandon BRANCH BASE HEAD` | Explicitly abandon the exact inspected candidate |
| `/memory-status` | Inspect the project's managed memory status |
| `/parents [stop\|allow\|approve N]` | List [parent stores](memory.md#parent-directories), limit inheritance or approve a displayed parent for this destination |
| `/personal [on\|off\|approve\|profile]` | Choose [personal memory](memory.md#choose-personal-memory-here), review its recipient or confirm [profile entries](memory.md#personal-profile) |
| `/memory-history [HASH]` | [Browse changes, trace origins and preview note reverts](memory.md#compare-memory-revisions) while idle, or inspect a full hash for writers, versions and instructions |
| `/cost` | Inspect session and part usage, estimated prices and provider time |
| `/metrics [json]` | Show settled operation counts and durations in this invocation |
| `/retry` | Retry the last local submission when its exact durable turn is safe to reuse |
| `/search [--owner ID] [--session ID] [--kind KIND] [--tools] TEXT` | [Search retained words](memory.md#search-retained-words) while idle and press Enter to open a source |
| `/dream` | Run consolidation and show the published counts |
| `/dreams [BRANCH]` | Read published changes or inspect a retained dream candidate |
| `/undo-dream` | Review and confirm undo of the latest membership, stage or learned value change |
| `/quit` | End a solo session or detach while other clients are connected |

Ctrl+P preserves an idle draft. Tab switches between the parts and
relationship lists. Select with ↑ or ↓ and press **t** for that
identity's state timeline. On the relationship list, press **a** for
activity, **h** for history or **n** for notes. Use PgUp/PgDn within a record, →
to load an older page, ← to return to the list and Esc to close.
See [inspection and privacy](memory.md#inspecting-parts-and-relationships).
During a turn `/parts` shows the active roster immediately.

Press **d** in either list or submit `/dreams` while idle to review published
dreams. Use ↑ and ↓ to select, → for the next page and PgUp/PgDn to read.
Press **u** on a dream marked **can undo** to restore membership and changed
stages, keeping summaries and later work. Tab switches to retained candidates.
Press Enter to inspect one. On a verified open proposal, F3 accepts the
whole dream and **r** asks to discard it with its summaries. F2 confirms
undo or rejection and Esc cancels. On an unresolved outcome F2 checks the
original decision. See [candidate recovery](memory.md#pending-dream-candidates).

All six built-in frameworks support `protection`, `polarization` and
`alliance` among two to four distinct active parts. Other modes can
name their own kinds and set their own group sizes.
Relationship focus normally lasts three completed turns. Use `/focus auto`
to release it early. In IFS, focus gives members a place in the discussion.
Only an alliance with matching current bids can answer as a group.
Address a member to hear from that individual. Activating the same kind with
the same members in another order reuses the relationship and its history.
A framework may assign sides in the order you give, restrict messages while
the relationship is active or change focus on a cue or a current state report.
A refused message returns an explanation to its sender.

A mode may require a peer's agreement before contact, a task or a proposal
to join a group. Kuru asks about the step without sending its content.
A refusal or withdrawal blocks delivery. Activity shows the effect and any
members' degrees behind a shared voice. Open matters can outlast speaking
focus. If a mode lets a part mistake its own idea for a peer's, the
completed reply identifies the true source and the apparent one.

Use `/parts` to find unambiguous identities; roles containing multiple members
need a unique name or ID. The human user can inspect private memories; parts
receive only the memory available to their own identity.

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
level once. You can see its baseline, current level and any signal needed
to release a hold. No clock runs between turns.

## Membership changes

When idle, use `/units` to see public names, roles, stable IDs and standing. For example,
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

Cancelling active work signals the runtime and waits for the operation to settle.
The submitted prompt remains in the conversation. If the answer checkpoint won
the race, Kuru displays that answer. Otherwise it adds the fixed marker `Turn
interrupted; no completed answer was committed.` The marker survives later turns
and session resume without claiming that external work was absent or rolled back.

To keep the turn running, select a running parallel read with F6 and stop
only that call with F8. The calling part receives one result per call in the
original order. After an interruption, completed and failed results remain
in that part's session history. Check any effect marked unknown before
trying it again. An interrupted `run --json` batch can emit a status report
with a `tools` array of per-call outcomes and no answer. Check the exit code
first. A blocked output destination can leave a partial or missing report.

`/retry` addresses only the last durably retained local submission. It reuses the
same turn ID, exact prompt and target. A completed turn returns its stored result
without another provider or tool call and without adding another displayed pair.
An interruption before possible dispatch can finish safely under the same ID;
its earlier marker remains visible. If external dispatch may have occurred, Kuru
refuses the retry and explains that entering a new prompt starts new work.
Clients attached to the session follow a retry under its original turn ID. Kuru
never retries automatically and does not provide an arbitrary turn-history
browser.

During a turn, press Enter to add a correction at the next model request.
Requests and tools already running finish normally. The queue above your
draft marks [messages waiting to join](interface.md#choose-when-to-send). If Kuru
finishes first, the correction starts the next turn ahead of queued messages.
Press F9 for a separate turn. During compaction or a dream, either key queues.

While a message is waiting, take it back to edit before your draft or discard
it. Take back a command only into an empty draft. The queue and draft share
128 KiB. Wait for any review prompt to clear before submitting text.

`/help`, `/auth`, `/clients`, `/jobs`, `/status`, plain `/config`, `/copy`, `/theme`, `/parts`, `/cost` and `/quit` run immediately.
Session changes, `/login`, `/logout`, `/parents`, `/personal` and pickers including `/relationships`,
`/dreams` and `/undo-dream` require idle submission. Other commands join the queue.
Each result, even a limited answer, starts the next entry with its
own permission checks. Cancellation, failure, switching sessions or opening
a session picker restores queued messages above your draft and lists withdrawn
commands. Quitting drops waiting entries and reports how many were unsent.

Start a draft with `/` to see commands, usage and descriptions. Matching ignores
case and hyphens. An exact name comes first, followed by prefixes, later words
in names and then words in descriptions. During work, each row says whether the
command runs now, queues or is refused. Opening and browsing the list is local.

Use Up and Down to choose. Tab fills only the name, keeping existing arguments.
Tab and Shift+Tab cycle until you edit. Enter runs the highlighted command once
or waits for a required argument. A description match needs an explicit selection.
For commands that quit, remove or reverse saved work, type the full name or move
the highlight to it. Otherwise Enter only fills the name.

After a space, the composer hints at the remaining arguments. For a known model,
effort, mode or part, press Tab or move to a value and press Enter to fill just
that argument. Press Enter again to submit. When the footer says
`↵ run as typed`, Enter submits the draft even if a single longer value
matches. For example, press Tab to complete `/mode dia` before submitting
`/mode dialogical`. If you changed the Send key, the hint shows that key.
Escape dismisses suggestions and keeps your text. A second Escape cancels
active work.

`/clear` drops rendered conversation rows in this terminal. A resumed
session still has its stored history. `/status` reports the current local view,
including a `Memory:` line with the project's escaped memory directory; it does
not ask the provider for an update.

On a wide terminal, Activity shows how the mode starts a turn. **All**
asks the active pool unless you target one part. **Shortlist** asks up to
the mode's limit. **Facing only** goes straight to a speaker. Freudian
starts with all three parts on an undirected request. IFS starts with up
to three peers or goes directly to an addressed part. A skipped part
receives no draft request.
It keeps its identity, private memory and messages. When the mode allows,
a message, a new relationship or a peer task can bring it in later.
The activity entry names the cause and leaves the private text out.

When a mode ranks opportunities, Activity reports the tier and the reason
it came forward. It also shows directed links that blocked a delivery,
changed strength or affected activation, and declared contacts with a
person, group or the surroundings. Tiers and links are numbered from 1 in
the terminal. These entries describe decisions and stay outside the chat.

When a mode declares a state, process or drive, the activity view shows its
modeled degree from 0 to 1. An external centre appears under the name of its
set. A `unit-degree` event in the full trace preserves the value. Choosing a
silent unit to speak returns an error naming that unit.

Speaker activity identifies the selection dynamic, rule, any fallback
and the measured activation when available. A completed turn's JSON
trace preserves the choice. A headless public stream reports just the
public identifiers in `detail.selection` on selecting and completion.
See the [stream record format](../apps/kuru-docs/reference/commands.md).

The first time Kuru opens a project's memory, the status line above the composer
shows `Memory ready · kept until removed · /status · "DIRECTORY"`. It stays until
your first key or paste, is not part of the conversation, and is shown once per
project. Command output and notices such as `/help` stay where they appeared in
the conversation as later turns complete.

You can add a terminal prompt command as `.kuru/commands/NAME.md` in the project
or `commands/NAME.md` under Kuru's user configuration directory. The Markdown
file begins with YAML `name` and `description` fields between `---` lines;
`name` must match the lowercase file stem. Its remaining text is the prompt.
For example, `.kuru/commands/review.md` registers `/review`. Running
`/review some notes` sends that captured prompt plus the separately labeled,
literal `some notes` as a normal user turn in the current session. Arguments
are optional; the command never runs a shell. `/help` and Tab show the effective
entries after workspace
trust; built-in names win collisions, then project entries, then user entries.
Malformed or oversized entries are omitted with a bounded notice. See
[prompt-source bounds and approval](configuration.md#skills-and-custom-prompts).

`/notes` returns the selected identity's newest 100 durable notes with the
selected mode, canonical identity, requested limit, and `truncated` metadata.
A classified note shows its kind and holder even when the mode keeps the
note out of the holder's request. The panel also identifies any linked
account and the source and status of a [shared contribution](memory.md#accounts-and-transfers).
Use `f` and F2 to forget a transfer. Forgetting a waiting message cancels
its delivery. Use `/memory` for that identity's history.

## Choose how to talk

The header shows the current conversation profile. Use `/profile` to see the
choices. Kuru includes just `default`, its ordinary instructions. To try your
own wording, [write a profile](configuration.md#conversation-profiles), then
choose `/profile NAME` between turns. The next turn uses those instructions.
`/profile default` restores the ordinary wording. Changing profiles keeps
the same parts, permissions, private memory boundaries and exercise progress.

Your session keeps its own choice. New sessions and forks use the project's
last selection. If you change the instructions or remove a selected file,
choose again on the next launch before sending another turn.

`/exercise` shows what this mode offers and the last exercise state. The
built-in modes currently offer no exercises. Where a mode offers one,
`/exercise NAME` opts in for this session alone. The top row shows the
exercise, current step, completed turns and turn limit. You can leave at
any point with **Ctrl+Q** or `/exercise exit`. This also cancels a turn
in progress and preserves the transcript, saved notes and speaking focus.

Resume to continue from the recorded step. Forks start without an exercise.
The exercise ends when its steps finish, the turn limit is reached, you
leave or you change modes. Another message cannot restart it. Kuru's
frameworks are software interpretations. They provide no clinical treatment
and make no claims of sentience.

## Internal procedures

A mode can prioritize a named matter ahead of the most active one.
Activity shows which matter took priority and why. A shared procedure
can ask peers to work through such matters in order across sessions.
The built-in modes currently have no procedures.

Use `/procedure` to refresh the status. A running procedure appears above
the conversation. **Ctrl+Q** or `/procedure stop` cancels this terminal's
active turn and records a stop across the project's sessions in this mode.
A sibling already working can finish its turn. Its next turn honors the
stop. No later message restarts that same plan.

An exercise you choose pauses the procedure in your session and takes
over the top row and **Ctrl+Q**. You can still use `/procedure stop`.
Internal work never opts you into an exercise.

## Choose a model for one part

With [part assignments](configuration.md#assign-a-provider-to-a-part),
`/model @` shows each part's current provider and the source of its
choice. To change a file assignment, edit `part_models`. Use `/cost`
to see which services actually answered, including earlier choices.

For a Codex session, `/model @` or `/effort @` lists each current pair and
where it came from. Use `/model @Reality` to open a picker for Reality in
Freudian mode. Use `/effort @Reality` to pick an effort on that model.
You can also enter `/model @Reality MODEL_ID` and `/effort @Reality LEVEL`.
For spaces, use `/model @"New Planner"` or the ID from `/parts`. Use a
relationship's own ID to set its pair. A change applies on the next call.

`/effort @Reality default` asks the provider to choose the effort. To remove
the saved pair, choose **Clear saved choice**, `/model @Reality clear` or
`/effort @Reality clear`. `clear` requires a part. Use `/effort default` to
clear the explicit project effort.
A higher-priority file can still supply a pair. See [configuration
precedence](configuration.md#codex-choices-by-part). Omit `@PART` for the
project-wide setting. Prefix a literal reserved value with `=`, for example
`=clear`, `=default` or `=@model`.

A nonempty advertised list limits new efforts. With no list or no matching
catalog entry Kuru preserves your choice. If that list later changes, Kuru
reports conflicts at startup and keeps the pair. A provider refusal names
the affected part and setting. Kuru never switches to a substitute model.
Other parts can continue if the phase allows it.

## Run your own command

Start an idle draft with `!` and your command, such as `!git status --short`.
Press Enter on macOS or Linux. On Windows press F9. Windows consoles can
deliver pasted returns as individual keys, so Enter keeps a newline in a
shell draft. Busy commands stay in the composer for explicit submission.
A leading space lets you send a prompt that starts with an exclamation mark.

Kuru asks the ordinary shell permission question unless a rule or grant
already resolves it. A deny rule stops execution. Once covers just this
invocation. Session and Always can also authorize later shell requests
from parts. Esc or Ctrl+C cancels the request or stops the owned Unix
process group or Windows Job. A process that leaves it can survive.
An uncertain cleanup or save does not undo the command. Check its effects
before running it again.

Commands use `sh` or stock Windows PowerShell with closed input and
captured output. They start in the project root except under
[restrictive Windows profiles](configuration.md#restrictive-profiles-on-windows).
There, the initial PowerShell file commands use the project as their
logical location. The native working directory is the Windows system
directory. Use your own terminal for interactive programs. The built-in shell passes a limited set of command search,
home, temporary, locale and standard platform paths. It omits other
exports, provider keys, proxy settings and inherited `PSModulePath`.
**The default is unrestricted.** Commands can access Kuru's private state,
other files and networks with your permissions. Check `/shell-profile` or
select a [profile](configuration.md#shell-profiles) before running a command.
Direct commands skip actor lifecycle hooks.

A command starts no model turn. Kuru saves a labelled user entry with the
command, exit status and bounded output. Later prompts can include it
under the mode's public history policy. The filter removes recognizable
secrets from commands and output before storage. It can miss secrets.
Avoid putting sensitive values in commands or printing them.

## Dictate or read aloud

Voice starts off. For local English dictation, type `/voice local`. To
upload a recording through your current ChatGPT sign-in, select
`/voice chatgpt`. No other account or API key is used for transcription.
Kuru stops voice activity if the terminal is too narrow to show its source.
Press Alt+V while idle to record, then Alt+V again to insert an editable
draft. Esc discards it. Check the text before sending, especially any
leading slash or shell command. Voice cannot answer approval prompts.
Bind another toggle with `composer.dictate` in your personal shortcuts.

The selected source and activity appear on screen or as plain lines.
Pausing does not stop capture. At 8 MiB (about 262 seconds) Kuru ends
capture and transcribes the clip. You can move the pointer or scroll while
recording or transcribing. Typing, leaving the composer or losing focus
cancels dictation. Kuru discards recordings. Only submitted text follows the ordinary
provider, tool, hook and history paths.

`/voice read on` reads newly settled public answers locally using Flite,
naming each speaker. Assign a voice with `/voice assign NAME kal` or
`/voice assign NAME slt`. Up to eight replies can wait for the terminal
to regain focus or a review or question to close.

While **Playing** appears, the first Esc stops playback. Press Esc again
to cancel a running turn or dismiss a review. Playback also stops on
`/voice stop`, starting a recording, losing focus or opening an external
editor. Interrupted playback stays stopped. Use `/voice read off` to
stop reading or `/voice off` to disable both features and clear assignments.

Check microphone access for the requesting terminal on macOS, desktop
apps on Windows, or the default PulseAudio or ALSA device on Linux.
`kuru voice check` speaks a fixed phrase, transcribes it and speaks a reply
in memory. It opens no hardware.
`kuru voice licenses` lists the included models, engines and device notices.

## Attach an image

On the ChatGPT subscription route (`codex`), type a prompt, press Alt+I
and enter one path relative to the project. Press Enter to attach on macOS
and Linux, or F9 on Windows. Check the dimensions in the composer. Repeat
to add more. Alt+I also opens your selection. Use ↑ and ↓ to inspect it,
Delete to remove an image and Esc to return. Send the plain prompt with
the same Enter or F9 key. If Kuru refuses the message before recording it,
for example because the model takes no images, the text and images return
to your draft.

To paste a screenshot, copy the image, press Alt+I and then F2.
The panel labels the selection **Clipboard**. Kuru checks the desktop
clipboard only on that keypress. If there is no accessible image, for
example over SSH, save the screenshot in your project and attach it by
path. On Linux the selection must be available through Wayland data
control or X11.

Esc discards a pending selection. A desktop service already handling a
request may have to return first. Linux checks for cancellation while
waiting on the image stream. It stops if the source sends nothing for five
seconds. A slow transfer that keeps going can finish.

For a one-shot run, repeat `--image` in the order to send.

```sh
kuru --provider codex run "Compare these diagrams" --image before.png --image after.jpg
```

The normal `file_read` rules apply in the selected session's workspace.
An explicit denial blocks the file. A headless run that still needs
permission returns status 3 with `permission_required` on stderr. A bad
image returns status 2 with `image_rejected`. The last line is JSON.
Scaling notices go to stderr. An exact retry must supply the same
prepared images in the same order.

Use PNG, JPEG, still GIF or still WebP up to 20 MiB per file. Kuru
scales the longest side to at most 2048 pixels. It sends the pixels
you attached, even if the source file or clipboard changes. **Check for secrets
first.** Text redaction cannot inspect pixels. Images remain in the
conversation and typed exports. See the [size, model and history
limits](protocols.md#subscription-image-input).

## Edit and recall prompts

Press Ctrl+O in an idle composer to edit the full draft, including text
inside compact paste chips. Save and exit to return. Review the draft and
press Enter to send it, or Ctrl+Z to undo the import.

Kuru uses `VISUAL`, then `EDITOR`, from the environment that started the
app. Set either to a program name or absolute path with optional arguments.
Quote paths containing spaces. For an editor that otherwise returns
immediately, use its wait option, for example `VISUAL="code --wait"`.
With neither variable set, Kuru names and opens Notepad on Windows or
`nano` or `vi` on Unix. Project settings cannot select this program.
The editor process must stay open until you finish. If a Windows launcher
hands the file to an existing app and exits, use a command that waits.

Kuru stages a private file outside project file tools. Use a trusted
foreground editor. It runs as you and may keep its own history or backups.
Save as UTF-8 within the 128 KiB composer limit. Both LF and Windows CRLF
line endings are preserved. A launch failure,
interruption, nonzero exit or invalid save keeps the original draft.

Typing, pasting or deleting replaces the highlighted selection. A compact paste
expands before an edit, cut or copy changes or sends its hidden contents.
Repeat the action after review. Without a selection, Ctrl+X removes the paste
at the caret. A clipboard request can carry up to 64 KiB. The terminal might
ignore it. Undo restores a cut. Ctrl+C still cancels or quits.

Ctrl+R searches for literal, case-sensitive text. Up and Down cycle matches.
Enter accepts a draft for editing. Escape restores the previous draft.
The footer reports the session ID prefix and says when the window is limited.
Kuru reads up to 32 recent submissions from the current session first, then
other active sessions in the same project, up to 128 prompts and 512 KiB total.

A dispatched prompt is private project memory, including its pasted text or
the original custom command. Kuru remembers an addition when it enters the
turn, including the original wording of any text a hook rewrote.
Pending queue entries, local controls, retries,
scripted turns and replies stay out of recall. Removing a session hides it
from subsequent searches until restored. Treat full [memory exports and
backups](memory.md) as private. Purging project memory removes stored prompts.

## Mention a project path

Type `@` at the start of the draft or after whitespace. Try `@rvbk` to
find `src/river_bank.rs`. Letters can be separated and case does not matter.
Use Up and Down or Page Up and Page Down to choose a row. Enter or Tab replaces
just the query with the project-relative path. A directory ends in `/`.
Names with spaces, quotes or non-ASCII characters get double quotes with JSON
escaping. Review the draft before sending or queuing it.

Escape keeps the exact characters you typed, including a literal `@`. This
works during a turn too. A second Escape cancels the turn. An address like
`me@example.org` does not open the list. A bracketed paste stays literal.
Windows delivers pasted text as keystrokes, so a pasted `@` can open the
picker and a following Enter can select a result. Check the draft first.

Kuru looks under the tool root, including hidden files. F10 also includes
ignored entries. Links, protected names, private state and explicit read or
list denials stay out. An ask rule allows the name to appear. Browsing names
creates no grant and activates no nested instructions. Only the path text goes
into your message. A part that needs the contents must request a separate
tool read, with all normal checks.

The list stops at 10,000 entries or 1 MiB of path names. Check the picker
for omissions, unreadable entries or truncation. Dismiss and reopen to scan
again. If a path would exceed the shared 128 KiB limit, the draft stays intact.

## Usage and context

`/cost` includes inference for deliberation, speaking, peer consultation and
dreaming, plus manual and automatic compaction. It includes reported usage from failed or interrupted work. Cache reads and writes are included in total input. Reasoning
output is included in total output. On [Messages](protocols.md#anthropic-messages),
`/cost` reports known cache writes separately and marks any missing
write price as incomplete. A completed `/retry` does not make a new provider call or add
usage.

Below the session totals, `/cost` shows the current selection for each part and
relationship, plus their recorded calls, tokens, estimates and summed provider
time. Page down for more rows. Archived IDs retain their own totals. A current
choice can differ from the one that incurred a cost. Provider time adds each
send attempt, including retries, and excludes permit waits, context preparation
and retry delays. Parallel calls can add up to more than elapsed wall time.
Older calls without timing leave an unknown or incomplete total.
The provider name comes from the recorded invocation. When a part used
multiple services or a request was rejected or left unconfirmed, a row
for each service shows its answered calls, sends and rejections. A retry
or a move between [pool keys](configuration.md#ordered-api-keys) counts as
another attempt. An unknown transport outcome remains unconfirmed.

When a [fallback chain](configuration.md#choose-a-fallback-provider)
moves a part, Kuru displays a notice naming the part, both entries and
the reason. Check `/cost` for the failed attempts and the service that
answered. The move lasts through this turn. The next turn starts from the
ordinary choice. The notice stays out of model context.

In a script, look for `provider-moved` in `run --json` events or the
status phase of a streaming run. Kuru also writes a short message to
standard error. If an alternative needs confirmation, the command stops
with status 3. Open the project interactively to review that destination.

If configured, the [draft tier](configuration.md#codex-deliberation-tier)
appears above the part rows. A row marked `project` uses this tier for
deliberation and the project model for the reply. Each invocation uses its
own recorded price. A separate model or effort also separates cache keys,
so check the cached input and total estimates together.

A provider can advertise rates directly. You can also set
[assumed rates](configuration.md#model-assumptions) per model and provider.
`/cost` shows separate subtotals for these sources. The status row labels
assumed and advertised rates, and shows `mixed · /cost` for multiple known sources.

Missing reports and prices are shown as unknown or incomplete. An incomplete
estimate names the priced terms it left out, such as a long-context tier or a
cache-write rate, and a term that cannot be decided is never applied in part.
Each record keeps its raw per-kind token components and its recorded price, so a
later reading can apply a term this version does not price. Sessions created
before usage accounting remain labelled as having incomplete historical totals
when resumed. Estimates use the price terms recorded for each invocation; later
catalog changes do not reprice earlier work. For ChatGPT subscription access,
an API-equivalent estimate is a comparison with API prices, not a bill or a
measure of remaining subscription quota.

The context indicator describes one request, preferring the facing speaker when
available. It is not a shared context window for the whole pool. Token estimates
name whether they use local `o200k` tokenization or a byte fallback; neither is
an exact provider count. Matching common prompt prefixes do not establish a cache
hit. Different model or effort choices split cache keys. Only a provider's
reported cached-input tokens count as observed cache use,
and an absent report remains unknown. Assumed window limits and omitted history
are labelled. The header shows the active mode.
The composer keeps model, effort and permission controls next to the
context and session cost estimates. The figures agree with `/cost` and
`/permissions`. Earlier conversation
rows omitted from the bounded display remain in storage. See
[context budget](configuration.md#context-budget) for fitting and reserve settings.

## The live interface

On a fresh welcome screen, click a recent conversation to resume it. Kuru
shows up to three active sessions in this checkout, with their framework,
public prompt preview and UTC time where available. Use `/sessions` to
browse the full list, including on a small screen.

Click a toolbar shortcut to use it, or click a setting and choose a row
in the picker. Command suggestions fill the draft for review. Files insert
a path. In the composer, click to position the caret and Shift-click to
select text. During a turn, click a queued draft and choose **edit** or
**discard**. On a [tool request](interface.md#review-a-tool-request) or
workspace instruction review, click an enabled answer after reading the
scope. Press F12 to give the mouse back to your terminal.

On wide terminals, questions sit beside replies. The side column aligns
tool calls and token counts with their turn and shows the roster where it
fits. Narrow panes stack the conversation above the editor. Use `/parts`
for the full list or see [Working during a turn](interface.md) for how
to send a correction, check a read or review a request.

Click a turn number, speaker or token count to inspect that exchange.
Click a sidebar part to see its role and latest public reply in this session.
Press Escape to close the detail. The selected recipient stays the same.

Activity shows peer routing and phase changes without printing private peer
messages or state notes. A `draft omitted` entry means the draft did not fit
in the speaker’s input. Use `/drivers` for the recorded contributors when
older events have scrolled out of view.

While the selected speaker responds, a provisional preview shows its latest
text, including an unfinished line. A separate thinking region shows a
provider-supplied visible summary or the current activity when no summary is
available. That activity label names what is actually happening: `Responding`
while facing text or a visible summary is streaming, the generic `Calling
tool` while a tool call's arguments are still streaming and the provider has
not yet named it, and `Calling {name}` with the tool's raw catalog name once
the call is dispatched. When the speaker has more than one call in flight at
once, the label names whichever was dispatched most recently; it returns to
`Responding` the moment every one of them has settled, never lagging behind
on a name whose call already finished. Tool arguments are never read,
retained or shown. This also works when a relationship speaks; private
deliberation, peer consultations and dreams remain hidden.

The preview keeps a bounded tail and indicates when earlier text is omitted.
If tools lead to another speaking round, the next draft replaces the previous
one. The completed answer replaces the preview and enters the conversation
once. Cancelling clears the preview; provisional text and visible summaries
are not saved or replayed by resume or `/retry`. Scripted `kuru run` text and
JSON output remain final-only.

The terminal defaults to [Auto](configuration.md#automatic-review) for
eligible requests. `/permissions explicit` switches to human prompts while
keeping your grants and rules. Press F5 and Tab to select a reviewer, set
guidance, or choose whether to review host shell commands automatically.
When a tool needs your decision, it pauses above the composer. The
prompt shows the tool, a redacted preview and the exact grant scope. Ordinary
typing and paste continue to edit your draft; 1–4 or Alt+1–4 answer the
prompt (plain digits work in terminals that swallow the Alt modifier).
Escape or Ctrl+C cancels the active turn without granting the pending tool.
Once covers this invocation; session and always cover the displayed exact file
or whole-tool scope. If that scope cannot be shown completely without redaction,
the prompt offers only once and deny. The permission chip shows the mode
and grant counts as space allows. F5 or `/permissions` opens the grants tab.
Use Up/Down to select a grant, PgUp/PgDn to read a long scope, and Delete to
revoke it. Up/Down scrolls long scopes in a pending permission prompt.

Each [framework portrait](interface.md#framework-portraits) draws a
different pattern with braille characters. On a truecolor terminal, a faint
highlight travels through the dots over 24 seconds. The dots stay in place
while you type. The focused pane refreshes this highlight up to four times
per second. During a turn, activity can update up to 12.5 times per second.
Motion is on by default.
`KURU_REDUCED_MOTION=1 kuru` is an accessibility startup override that makes
ornament static. The actual operation timer still updates. No special icon font
is required.

F1 opens a live theme preview. Use Up or Down, then Enter to apply or
Escape to go back. This keeps your draft intact and works during a turn.
`/theme ember` applies a named palette for this run. See
[terminal presentation](configuration.md#terminal-presentation) to
choose a default, make your own theme or match your terminal background.

Look beside the draft for the model (F2) and effort (F3). The header shows
the framework (F4). Pickers accept typed or pasted filters and keep your
unsent draft. In wider panes, F4 previews the selected framework. The version
line shows short digests for the highlighted profile and the shared prompts,
with any author label. Enter applies the selection. Choose `default` in the
effort picker to clear an explicit effort setting.

Kuru remembers your choices for the current project across launches. A new
launch opens a new conversation. Use `--resume` to restore an existing one.
See [configuration precedence](configuration.md) for how temporary command-line
and explicit configuration overrides interact with remembered choices.

See [terminal design](interface.md#terminal-design) for the visual system and its implementation.

## Scripted conversations and sessions

Each `run` command sends a live turn to the selected provider. Check
`kuru trust status` in the project first. If approval is needed,
[review the workspace](configuration.md#workspace-trust) before scripting
a turn. Choose one example at a time.

```sh
kuru --mode jungian run "What could go wrong with a database migration?"
```

```sh
kuru run "List three checks before a migration." --json
```

Use `kuru sessions` to find a session ID. Pick the operation you need and
replace the placeholders before running it.

```sh
kuru sessions
kuru sessions rename SESSION_ID "New label"
kuru sessions remove SESSION_ID
kuru sessions restore SESSION_ID
kuru sessions fork SESSION_ID SETTLED_NODE_ID --label "New branch"
kuru sessions export SESSION_ID --format jsonl --output transcript.jsonl
kuru sessions export SESSION_ID --format markdown --output transcript.md
kuru sessions share SESSION_ID --output conversation.html
kuru sessions workers SESSION_ID
kuru sessions worker-export SESSION_ID WORKER_ID --output private-worker.json
kuru --continue run "Continue the latest active session."
kuru --resume SESSION_ID run "Continue from our last turn."
kuru --resume SESSION_ID run "Continue from our last turn." --turn-id TURN_ID
kuru memory notes ID --limit 100
kuru memory parents
kuru memory diff FROM TO --owner ID --limit 100
kuru memory blame ID --note SEQUENCE --at HASH
kuru memory revert ID --to HASH
kuru memory revert ID --to HASH --apply TOKEN --keep SEQUENCE
kuru memory edit ID --note SEQUENCE --text "Replacement wording"
kuru memory edits ID --note SEQUENCE --limit 20
kuru memory forget ID --note SEQUENCE
kuru memory candidates --limit 16
kuru memory candidate-status BRANCH
kuru memory candidate-abandon BRANCH --base BASE --head HEAD
```

For a declared public voice or face, the final answer includes the label.
The completed stream record also carries it in `detail.presentation`.
It is absent for ordinary replies. The separate `expression` events in
`--json` include the recorded influences and face settings. Those details
stay out of streaming status and terminal metadata.

JSON output includes `session`, `speaker`, `text`, `relationship`, token counts,
`limited`, `limit_reasons`, `response_outcome` and an event trace. New results
name `tool-calls` and `peer-rounds` separately; an empty model response is the
separate `empty` response outcome. `limited` remains for compatibility, and an
older limited record whose specific cause was not stored reports
`legacy-unspecified`. Session listing does not create a new session. `--resume`
selects the exact ID. `--continue` selects the latest active local conversation
started in the directory you opened, using durable catalog order. It skips
A2A listeners, A2A client conversations and served MCP sessions. Use
`kuru sessions` to review other sessions in the project. To continue a
client's public conversation locally, run
`kuru sessions fork SESSION_ID SETTLED_NODE_ID` and resume the fork.
Removing a session hides it from ordinary listing and
resume, but preserves its ID, transcript and revision history for restoration.
No session command deletes project memory. A fresh process asks again for
session-only tool grants.

Confirmed Git worktrees share project memory. Each session keeps its own
checkout for tools, file checkpoints, configuration, instructions, trust and
permission grants. `kuru sessions` includes a `workspace` object with the
directory, checkout label and status. The picker names the checkout and
marks moved or unavailable workspaces. An older session with no recorded
workspace belongs to the project's original directory. You can still export
or fork a session whose checkout disappeared. A fork runs in the directory
where you made it. See [project memory](memory.md) for storage boundaries.
If Kuru reports [earlier worktree memory](memory.md#earlier-worktree-stores),
list its sessions with `kuru sessions --separate-store DIRECTORY`.

When you select a session from a different checkout, Kuru names its directory
and checks its configuration, instructions and permissions before switching.
Explicit command-line settings still apply. A one-time trust choice covers
only the directory where you made it. For a headless resume, review
`kuru -C DESTINATION trust approve` first if the destination needs approval.
If review fails, the current terminal keeps its original session. On a
successful switch unsent messages return to the draft.

For `kuru run`, provide a nonblank argument, piped UTF-8 or both. With both
sources Kuru inserts `\n\nPiped input (literal data):\n` between them. The
128 KiB limit includes this separator. Use `--json` for the final object
or `--output-format stream-json` for versioned JSON lines. An exact retry
can change the output format. Select the original session with `--resume`
or, if it is still the latest in this directory, `--continue`. Use the same `--turn-id`
(1–128 UTF-8 bytes, nonblank, no controls) and the exact original input.
Kuru checks local access and credentials, returns a completed result without
provider requests, tool execution or exit dreaming, and refuses to replay
possibly dispatched work. If a historical ID exceeds that limit, inspect
session history. Shortening an ID can create a new request.
Add `--output-schema PATH` to require a JSON answer. The schema file
is limited to 64 KiB and cannot use external references. Its contents go
to the answering provider. A failed check exits 4 with no plain answer on
stdout. Final JSON and the stream's terminal record carry `validation`.
Reuse the same schema on an exact retry. The terminal can show a completed
checked result with `/retry`. To finish a checked turn interrupted before
dispatch, supply the same prompt, `--turn-id` and `--output-schema` to
`kuru run` in the same session.
See the [headless options and exit statuses](../apps/kuru-docs/reference/commands.md#headless-input-and-output).

For each new public request, Kuru records when the local memory service
accepted it. In a session export, `admitted_at_unix_ms` gives that time in
milliseconds since the Unix epoch (UTC). Added input, retries and forks keep
the original request time. An answer continued in a later transcript entry
links back to the request. A recorded shell command has its own time.
Older requests without a recorded time stay undated. Kuru keeps the original
conversation order even if the computer's clock changes.

Each public turn has a durable boundary ID. `kuru sessions` reports the latest
settled `head_node_id`. Open `/resume` or `/sessions`, filter by ID or label,
then press Ctrl+F on a session to see public words and the speaker at each
settled turn. Page Down shows older turns. Press ↵ to name the fork, then ↵
again to create it. Esc cancels naming and restores the draft. Leaving the
name blank or omitting CLI `--label` uses the source label and ID.

Forking copies the public conversation
prefix through that completed or terminally interrupted boundary into a new
session. Pending work cannot be a fork boundary. The fork and its source then
grow independently, while both use current shared project memory; forking does
not rewind private memories or topology. Existing legacy rows retain their
original bytes. Where a historical speaker or turn cannot be proved, exports
label the field as unknown instead of assigning the current part.

When a stored message arrived through a channel, the terminal shows a label
such as `via telegram · group:-10342` above the message. Copying it selects only
the message body. Forks preserve that label. In both session export formats,
`record.channel_source.channel` and `record.channel_source.conversation`
carry the original coordinates. Local messages omit `channel_source`.
There is no separate sender or delivery field. A private chat ID can identify
the sender, so check the conversation ID before sharing an export.

A `check-in via` label marks a scheduled turn. The message is the purpose
you supplied when you opted in. Both export formats include
`record.channel_source.scheduled` set to `true` only for these turns.
A printable selection identifies the scheduled channel and omits the
conversation ID.

For a human reader, [preview a printable selection](../apps/kuru-docs/concepts/sessions.md#share-a-selection-with-a-person)
with `kuru sessions share SESSION_ID --output conversation.html`. Choose
inclusive UTC dates with `--from` and `--through`, omit individual passages
with `--omit ID` and optionally include ordinary project notes with
`--note OWNER_ID:SEQUENCE`. You may select a visible dream episode's text,
excluding its source history. Digests and originals hidden by a digest
are unavailable. Use the printed confirmation command to save
the exact reviewed document to a new file under the same selected user.
The command reads one committed
revision without contacting a provider. Both preview and file are plaintext.

`kuru sessions export` writes one public transcript in chronological order,
including typed content, settlement and fork provenance. Markdown is the default;
JSONL has one manifest followed by transcript records. `--output` can replace a
selected existing file after checking its identity; without it, output goes to
stdout. This export omits private actor and relationship
histories, reasoning summaries, notes and candidate branches. Use `kuru memory export` for a complete
memory export. `kuru sessions`, `/export`, `kuru sessions export`, `kuru run --json`,
`kuru memory export` and the fork-boundary picker identify speakers by their
stored identity. Each listing, export or walk through the boundary picker reads
one committed revision. Other sessions can keep writing during that work.
Reopen the picker to see newer turns. Live presence is sampled separately and
Kuru checks the current driver and catalog before switching sessions. Each
session has one driver at a time.

The returned event trace freezes with the response. Periodic dreaming runs as
later maintenance, so its activity or failure cannot remove a completed answer.
An exit dream can finish after the shell returns. It has no overall time
limit. Provider failure or cancellation ends it through the usual cleanup.

Each serialized event remains exactly `{ "kind", "actor", "detail" }`, while
the runtime and terminal consume typed, projected event values. A settled tool
call adds a `tool-observation` event whose detail contains bounded projected
arguments, outcome, admission-to-settlement milliseconds, and receipt metadata
only. It occurs once for each attempted invocation; an optional `tool` start
activity has no outcome or receipt claim and does not add a second settlement.
Call IDs are request-scoped and are never globally deduplicated. `argument_bytes` is the UTF-8 byte length of serialized projected
arguments. `result_bytes` and `result_sha256` describe the same serialized
projected result value, including JSON string quoting and escaping; a call with
no result has zero result bytes and no digest. New journals use format 2
for text or format 3 for an image-bearing submission. Format 3 requires
the digest of the ordered input images and keeps the same event format.
Kuru replays older format-1 event triplets through their legacy projector
without rewriting historical revisions.

An identified MCP call carries `mcp.alias` and `mcp.original_name` alongside
`name` in the JSON detail of its start and settlement events. Plain tool
names remain valid start details. The same optional object appears in
headless tool statuses and interrupted batch reports.

A `hook` event records only the lifecycle event name, configured one-based
ordinal, opaque invocation/turn/call correlation, and `allowed`, `rewritten`,
`denied`, `observed`, `stopped`, `annotated`, or `failed`. It omits hook command
details and all payload, output, result, and annotation bodies. Hook annotations
remain separate private context records; they do not replace the displayed
answer or tool result. See [lifecycle hooks](configuration.md#lifecycle-hooks).

`kuru memory notes ID` reads an existing project's selected-mode durable notes
without starting a conversation, provider, or tool. It returns the same bounded
notes view as `/notes`: `mode`, canonical `identity`, chronological `notes`,
`requested_limit`, and `truncated`. Limits are 1 through 1000 and default to
100. An exact retained part or relationship ID remains readable after it is no
longer active; names and roles resolve only among active identities.
Classified notes include an optional `origin` with the owner, kind and
[recorded conditions for recall](memory.md#recall-of-a-classified-note).
Editing preserves that origin. Forgetting removes it with the active note.
Rows with role `transfer` include `origin.transfer`. You can forget this
copy but cannot edit the wording or recall a delivered message.

`memory diff FROM TO` compares two named revisions in the project. Supply
`--owner ID` for one identity in the selected mode. See
[comparing memory revisions](memory.md#compare-memory-revisions) for exact
candidate selectors, private excerpts and display bounds.

`memory blame ID --note SEQUENCE` reports the [recorded origin](memory.md#trace-a-note-to-its-source).
Use `memory revert ID --to HASH` to preview an earlier version of one
part's notes. Review the [per-note choices](memory.md#revert-notes-for-one-part)
before adding `--apply TOKEN`. Later notes stay current and absent notes
stay forgotten unless selected individually.

Run `kuru memory seal` to review the storage change. Close the project's
sessions, then run `kuru memory seal --yes` at a private terminal. First use
also needs an explicit recovery-key acknowledgement. For existing sealed
memory use `--recover-memory` to enter the original key without echo, as
in `kuru --recover-memory memory verify PATH`. See
[project protection and recovery](memory.md#project-protection).

For [personal records](memory.md#inspect-remove-and-recover-personal-records),
use `kuru memory --personal` before `profile`, `status`, `history`, `notes`, `search`, `forget`,
`export`, `backup`, `verify`, `restore` or `purge`. Use an exact owner ID or
`store/NAME` with the selected mode. Personal controls default to `ifs` and
do not load workspace settings. Project purge leaves personal records in place.
The project choice and the current recipient must both permit personal
context before a mode can use it. A2A and MCP clients have no such permission.
Use [personal profile controls](memory.md#personal-profile) to list, add,
correct and forget preferences and standing requests independently of a mode.

`memory edit` changes one note and retains the original wording. Summaries,
other dream notes and conversations stay unchanged and can still reflect it.
`memory edits` lists the earlier wording, editor and revision for each change.
It includes a confirmed revert that replaces a live note's wording.
`memory forget` removes the selected sequence even if the wording has changed.
It retains prior revisions.
For private replacements, use the [terminal editor](memory.md#correct-or-forget-a-note)
to keep the wording out of shell history.

`kuru memory candidates` and `/memory-candidates` inspect bounded pages of
retained dream candidate refs without changing them. Pass the returned opaque
cursor to `--after` or as the TUI command argument. Recheck one selected branch
with `candidate-status` before abandonment. A missing ref is reported with an
unproved operation outcome; closing and reopening does not turn absence into
proof. `candidate-abandon` requires the exact inspected branch, base, and head,
then rechecks them under the memory owner before changing the ref. Changed,
active, stale, or uncertain refs remain intact. These commands never promote,
merge, replay, or automatically abandon a candidate.

`kuru --resume SESSION_ID dream` runs explicit consolidation and
`kuru --resume SESSION_ID undo-dream` directly restores membership, stages and learned values.
Periodic dreaming follows `dream_every`; session-end dreaming follows
`dream_on_exit`. `--no-dream` disables automatic dreaming for that invocation.

After normal quit with completed work or a fresh successful `kuru run`, Kuru
hands the exit dream to a separate Kuru process. The shell returns after
handoff, without waiting for inference. A notice on stderr gives the exact
`kuru cancel-dream ID` command. Run it from any directory on the same machine
as the same user. It waits for the worker to finish cleanup. The ID expires
with that dream. Before the foreground command returns, Ctrl-C during Run
delivery cancels the handoff and leaves the saved answer intact. Reusing a
completed turn ID starts no new dream.

The worker keeps that session busy while it runs. It uses the captured
workspace, instructions, model and provider route, with no interactive
approval prompts. If the session, workspace, live memory owner or login
changes before admission, Kuru refuses the handoff. The worker can incur
provider usage after the shell returns. A later failure cannot change an
already delivered exit status. Inspect `kuru memory history` for published
changes and `kuru memory candidates` for retained work after an interruption.

## Workspace tools

```sh
kuru -C /path/to/project tools
kuru -C /path/to/project tool file_read --args '{"path":"README.md"}'
kuru -C /path/to/project tool image_read --args '{"path":"diagram.png"}'
kuru -C /path/to/project --allow-write tool file_write \
  --args '{"path":"notes.txt","content":"A working note."}'
kuru -C /path/to/project --allow-write tool file_edit \
  --args '{"path":"notes.txt","hunks":[{"before":"A ","old":"working","after":" note.","replacement":"revised"}]}'
```

`tools` and the TUI's `/tools` command inspect one shared catalog: built-ins,
filtered MCP metadata, and each configured alias's `disabled`, `live`, `stale`,
or `degraded` state. Stale metadata is descriptive only and cannot be called.
Use a returned stable namespaced identifier from a live alias when calling an
MCP tool. Discovery and calls fail clearly when a configured server is unavailable. Ask-capable tools remain
discoverable. Direct CLI calls use the same rules and saved grants as the TUI,
but an unresolved ask refuses immediately instead of opening a prompt.
The shell defaults to your process permissions. See
[tool permissions](configuration.md#tool-permissions) for legacy flags, explicit
rules, grant lifetimes and deny precedence.

A part can run a [background command](protocols.md#background-commands)
with `shell_start` and `{"command":"cargo test"}`. The current shell profile
applies at launch. The initiating part can read new output with
`shell_poll` or end the tree with `shell_kill`. Both take `{"handle":"…"}`.
Use [`/jobs`](interface.md#background-commands) to manage these from your
terminal. Direct `kuru tool` calls lack a session owner and cannot start,
read or stop a job. An unresolved permission ask or denial exits with
status 3, empty stdout and a JSON error on stderr.

When a [mode allows delegation](configuration.md#worker-handoffs), review
the entire brief before allowing a temporary worker to start. The worker
sees that text and applicable user and project instructions. Remove secrets before
sharing a task. Its answer goes back to whoever asked, which may be
another worker. Each worker has its own brief and transcript. Activity
shows the worker number, state and request count. The private transcript
stays out of the public conversation, session exports and forks.

When idle, use `/workers` to inspect [private worker transcripts](memory.md#private-worker-transcripts).
Select a worker with ↑ or ↓, then press Enter to see its brief. Move between
entries with ↑ or ↓, scroll with Page Up or Page Down and return to the list
with ←. Use → for the next page of workers when offered. Esc closes the
panel. **Unconfirmed** means Kuru has no final receipt for that worker.

Workers can use [workspace tools](architecture.md#temporary-workers)
under the initiating part's permissions. A review such as **worker 1 for
workshop.reader** names both. Check the requested path or command before granting
access. A worker cannot ask you a question. Its background commands stay
private to that worker and stop when it finishes.

A worker that reaches its [limits](architecture.md#temporary-workers)
returns a limited result. An otherwise successful `run --json` can still
contain `"limited": true`. Check `limit_reasons` for `worker-requests`,
`worker-transcript`, `worker-depth`, `worker-fan-out`, `handoff-share` or
the shared tool limit. A refused child can leave the turn limited even
when its requester returns an answer. In headless use, a missing approval
yields a `permission_required` worker event and blocks the proposed start
or operation.
Streamed terminal records include `worker_refusals`
counts for missing permission and denial when either occurred.

For a [hosted search](protocols.md#hosted-web-search), ask a part to
look something up on the public web using the ChatGPT subscription route.
Review the entire query before choosing **1 once**. Any text you approve
may become public. Direct `kuru tool web_search` calls without permission
exit with status 3 and empty stdout. JSON on stderr distinguishes
`permission_required` from `permission_denied`. Even with a grant,
search needs an active turn to charge its provider use.

`ask_user` takes one field, for example `{"question":"Which release should I check?"}`.
Only the person working in the originating interactive terminal can
[answer or dismiss it](interface.md#public-questions). Direct commands,
headless runs and remote submissions get `{"status":"unavailable"}`
without waiting. The normal tool budget and hooks apply. Replaying a
completed turn never repeats the question.
If a rule explicitly denies `ask_user`, a direct call exits with status 3
and reports `permission_denied` on stderr with empty stdout.

With a ChatGPT subscription a part can call `image_read` on a project
file. The part receives the [prepared pixels](protocols.md#subscription-image-input)
in its private tool result. A direct command prints just the format,
original size, final size and scaling flag. The tool card shows both
sizes when Kuru scales the image. Use a permission rule for sensitive
paths because the image itself can contain secrets.

For direct `kuru tool image_read` and `kuru tool lsp` requests, a missing
grant or explicit denial leaves stdout empty and exits with status 3.
Read the last line on stderr as JSON. It includes `tool`, `message` and
an `error` of `permission_required` for an unresolved ask or
`permission_denied` for a denial.

Native `file_write`, `file_edit`, and `file_delete` keep private, project-bound
before/after checkpoints in the private data directory. `file_edit` applies 1–64 ordered
exact-context hunks to one UTF-8 source capture. Kuru rejects stale,
ambiguous, overlapping or oversized edits. If the final bytes would be
identical, Kuru reports the unchanged file without replacing it or creating
a checkpoint. Each snapshot is capped at 2 MiB and the
project checkpoint inventory at 128 MiB (including conservative retained-stage
reservations) and 10,000 private inventory entries. A full inventory refuses another file
mutation before touching its target; checkpoints do not expire automatically.
Checkpointed writes to multiply linked files are refused before any effect.
Earlier `file_write` could replace just the selected pathname, but capturing
the required before snapshot could read an out-of-root alias that `file_read`
already refuses.
Pruning a settled receipt also forfeits its selected undo and exact-retry
evidence.
Shell and MCP effects are outside file checkpoint and undo coverage.

```sh
kuru -C /path/to/project file list
kuru -C /path/to/project file inspect CHECKPOINT_ID
kuru -C /path/to/project --allow-write file undo CHECKPOINT_ID
kuru -C /path/to/project file prune CHECKPOINT_ID
kuru -C /path/to/project file prune CHECKPOINT_ID --discard-uncertain
```

The TUI has `/file-checkpoints`, `/file-inspect ID`, `/file-undo ID`, and
`/file-prune ID [--discard-uncertain]`. Inspection shows IDs, paths, effect and
status without snapshot bodies. A durably applied checkpoint can be undone
after restart if the checked current file still matches its recorded post-state;
undo performs a new exact-file permission check and records its own effect.
File undo is separate from `undo-dream` and never rewinds conversation history.
If a process stops before the applied marker is durable, matching file bytes
or an absent deleted path cannot prove who made the effect. The checkpoint stays
unresolved and cannot be retried or undone automatically. Explicitly discarding
one inactive unresolved receipt forfeits its recovery and undo evidence without
changing the project file. Discard removes only a stage and empty access template
whose captured identities still match; if the target parent or those artifacts
were replaced, it refuses and retains the receipt for manual directory recovery.
A later target with a different checked identity or
bytes causes undo to conflict instead of overwriting it.

## Attach to a running session

In a running terminal, type `/clients`. From the same project and data
directory, an editor or script can run `kuru control attach SESSION_ID`
with the session ID shown there. It can see public activity immediately.
Compare its `control.hello` client ID with the list before giving it access.

- Use `/clients allow ID` to let that connection send prompts, add input and
  cancel a turn. Use `/clients revoke ID` to return it to watching. A unique
  prefix of at least eight characters works. A reconnect has a new ID.
- Check `/clients` for the order and sender of waiting entries. Edit only
  your own drafts. Prompts from a relay never run terminal commands.
- Keep the terminal open for tool and workspace trust questions. Prompt
  access does not include authority to answer either question.
- Use `/quit` to detach while others are connected. The terminal returns
  to normal immediately. Kuru can keep running in that process until
  the other clients leave and accepted work settles. When alone, explicit
  quit stops your own ongoing turn and reports unsent messages.

For an editor or script without a terminal, start `kuru control host` and exchange newline-delimited
JSON-RPC on its standard streams. The first response to `control.hello` names
the session. From the same project, `kuru control attach SESSION_ID` gives
a second client the same public activity. The original client can grant
that connection permission to queue prompts, add input to a running turn
and cancel a specific turn. Keep a copy of each draft until the driver
accepts it.

While idle, use `session.list` on the original connection to find a saved
session. Have other clients detach before creating, resuming, forking or
closing a session. On a switch use the new snapshot and session ID in the
reply. See [managing saved sessions](protocols.md#managing-saved-sessions)
for the request fields and examples.

To review individual tool calls in a trusted client, start
`kuru control host --review-tools once` and advertise the complete question
size your client can display in its hello. Use `--review-tools grants`
only if you also want to allow session and persistent grants. Add
`--review-instructions` for separate project instruction trust reviews.
Read the [control protocol](protocols.md#session-control) for framing, reconnects and
the limits on what each client can do.

## Local messaging accounts

Start `kuru gateway run` for Telegram, Discord and Slack.
Inspect each connection with `kuru gateway status` and press Ctrl+C in the receiver to stop it.
Run `kuru gateway list` to review invitations, senders, groups and bindings.
See [local administration](protocols.md#local-administration) for token input,
account authorization, audience review, revocation and rotation. Pair a
project only after checking the installation and sender.

A conversation bound to your open session can use it while the terminal
is idle. Incoming messages show their source above the reply and leave
an unfinished draft in place. Tool questions for that turn go to the
appointed direct chat. If the session is busy or unavailable, check the
local transcript before sending a new message.

### Scheduling a check-in

Check-ins start off. First pair a sender, let Kuru disclose the audience
and exchange a message so the conversation has a session. Use
`kuru gateway list` to find its binding ID. In a local terminal run
`kuru gateway checkins enable BINDING --minutes 120` to request a check-in
every two hours. Enter one line explaining the purpose, such as
“Ask how the migration is going.” Review the account, project, session,
audience, interval and limits before confirming.

One sender supplies the session for each conversation. Everyone in a
group can see the text, including information drawn from that session.
The usual mode chooses who speaks. The purpose and the reply appear in
the local conversation. Only one complete public text reply can be sent.
A permission denial, a tool that needs approval or an unreviewed workspace
can block the attempt. No reply can enable check-ins or raise a limit.

The first plan registers a per-user job with launchd on macOS, a systemd
user timer on Linux or Task Scheduler on Windows. Registration must succeed
before the plan is enabled. The job checks for due work once a minute.
A running gateway uses its own connections. Otherwise the job opens only
the required senders, then exits. A busy session stays with its existing
driver. After sleep or downtime, missed intervals become at most one late
attempt per plan.

After a Discord outage, the running gateway processes replayed messages,
including stop requests, before checking for due plans. Once Discord confirms
the session has resumed, you don't need to send a new message to restart
check-ins.

Each profile runs at most one receiver. For example,
`kuru gateway run --token-stdin discord` serves only that Discord bot.
Check-ins on all other accounts wait while this receiver holds the
profile, even if Discord goes offline or rejects the token. To run all
your saved accounts together, stop that receiver with Ctrl+C. Pipe any
missing credentials to `kuru gateway add PLATFORM`, then start
`kuru gateway run` without `--token-stdin`. Check each connection with
`kuru gateway status`.

Saved bot credentials also let check-ins run with Kuru closed. A token
piped to `gateway run` lasts only for that receiver. The scheduled
process also needs access to your selected provider.
It may have different environment variables from your shell. Keep Kuru
installed at the same path for updates. If you move it or change a pinned
package-manager location, stop all plans first and enable them again from
the new installation.

**Replies are answered only while a gateway is running.** Before sending,
a scheduled Telegram sender checks pending stop requests. Expired replies
cannot be recovered. A full or unreadable backlog blocks the send until
you start the gateway to process it. Discord and Slack can lose replies,
including stop requests, during downtime.

### Stopping and inspecting check-ins

Use the same `--profile` and `--data-dir` you selected at enrollment.
`kuru gateway checkins list` shows your active plans,
binding IDs and daily limits. To stop a plan, run
`kuru gateway checkins off BINDING`. Use `kuru gateway checkins off all`
to stop every plan for the selected local user. These controls work while
the receiver is offline. If wake-up cleanup fails, the off decision stays
in force. Repeat the command to retry cleanup.

In the terminal, use `/checkins`, `/checkins off BINDING` or
`/checkins off all`, including while a turn runs. While the gateway is
connected, a paired sender can reply `off` to stop contact in that
conversation. In a group, address the bot first. Only an account paired
with `--own` can text `off all`. Kuru can save a stop even if the bot
cannot send a confirmation. Check `kuru gateway checkins list` locally.
Use the local controls for immediate withdrawal if the connection is
unavailable.

The default limit is one delivery per conversation and three total
across your projects per UTC day. To change both limits, run
`kuru gateway checkins limits --per-channel 1 --total 2` in a local
terminal and review the new values. This does not enable any plan.
Use `--profile NAME` to select a different local user.

`kuru gateway checkins history` lists up to 20 attempts, newest first.
Repeat the same command with `--before NUMBER` to read earlier records.
Keep your profile and data directory options. Blocked and suppressed
attempts made no send. An uncertain outcome may already have reached
the conversation and consumes the allowance. Kuru keeps the receipt
without retrying that delivery.

## Authentication and service commands

To connect an MCP client, launch
[`kuru mcp serve`](protocols.md#serve-a-pool-over-stdio) from that client.
After workspace review, allow `pool_state` to share the public roster,
`ask_pool` to run ordinary conversation turns or `remember` to deliver
outside mail to one part or relationship. Each tool needs its own
permission. Close stdin or interrupt the process to stop it.

When the subscription is signed out, local commands still work. If you
submit a prompt, type `/login` at the prompt to keep that text while you
sign in. Use `/login --device` for a device code or `/login --no-browser`
to open the displayed URL yourself. Esc cancels a pending login. After
sign-in, press Enter to send your retained draft. Messages submitted during
sign-in queue automatically. Cancellation, failure or an account change
returns them unsent. If discovery fails, `/model` retries the subscription
listing without requiring another login.

Kuru remembers the first destination of a new, empty project. It asks
before sending existing conversations or project memory to a new recipient,
including on resume, in a new session, after restore or when an older store
has no destination record.

For an API connection, check the project, provider name, protocol, origin
and endpoint fingerprint before the session starts. Type `1` and press Enter
to share with this destination. Enter alone cancels without contacting it.
An exit dream can only use a recognized destination.

For ChatGPT, check the account, then press Right
and Enter to approve it for this project. Enter alone or Esc declines.
The conversation stays readable. Use `/auth` to review again.

An unconfirmed headless run exits with code 3. After any memory startup
notices, its final stderr line is a JSON object containing
an `error` of `chatgpt_destination_unconfirmed` or
`provider_destination_unconfirmed` and the next step. Open `kuru` with the
same project, data directory and provider settings to review sharing.
Signing in and listing models neither send a conversation nor grant consent.

`/auth` shows local authentication, account, expiry, sign-in storage and API-key availability.
The local key check uses the selected connection's first variable. Blank
or invalid text cannot establish availability. For a missing or unusable
key, `kuru doctor` reports `route_key_absent`. See
[sign-in and models](../apps/kuru-docs/guide/troubleshooting.md#sign-in-and-models).
`kuru auth` and the doctor's subscription check use `credential_location` to
indicate `native` or `private_file` where selected. See [authentication](configuration.md#authentication).
`/logout` takes effect without a confirmation. It leaves Kuru open, reports
revocation separately and leaves environment keys intact. Keep codes and
login URLs private. These details appear only in the temporary account panel.

`kuru doctor` checks local evidence. Add `--online` to request a model
listing from the selected, authorized route and independently check the latest
release manifest. Doctor sends no prompt, refreshes no credentials and does
not install anything. Both modes accept `--json`. A new version alone leaves
the exit code at zero. See the [condition index](../apps/kuru-docs/guide/troubleshooting.md#online-checks)
for the meaning of `provider_catalog` and `release`.

`login` starts browser sign-in for ChatGPT subscription access.
`login --no-browser` prints the URL for you to open; `login --device` uses device
authorization. `auth` prints redacted local authentication status as JSON, and
`logout` requests revocation of the stored ChatGPT grant and reports the
remote result separately from local sign-out. These commands manage Kuru's own
private auth store without a Codex executable or another application's tokens.
After successful sign-in, Kuru lists available subscription models. A listing
failure preserves sign-in and offers `kuru --provider codex models` retry guidance. Ordinary
authorized startup and `kuru models` fetch the current provider catalog, including newly
advertised models; no application update is needed to discover them.
See [authentication configuration](configuration.md#authentication) for storage
and API-key provider selection.
`config` prints configured values and CLI overrides, redacting MCP environment
values and omitting saved project selections without opening memory. Automatic
ancestor configuration that grants process, mutation, executable, credential-route
or endpoint authority is reviewed for the exact canonical workspace before it is
activated. Use `trust status`, `trust approve`, `trust revoke`, or the
non-persistent `--trust-workspace-once` flag; see
[workspace trust](configuration.md#workspace-trust) for command-specific behavior
and its process-authority limits.
`serve` exposes the authenticated local A2A subset; see [protocols](protocols.md).
`update` installs an explicit verified release or rebuilds a chosen source
checkout; see [installation](install.md).

Runtime-owning commands keep a private per-project operational ring at
`<data-dir>/diagnostics/<project-hash>/trace-{0..3}.jsonl`: four files of at most
64 KiB each. `--debug` adds bounded operational status detail to those files and
prints the resolved ring directory once on standard error. That detail includes
the shape of each reconciled provider stream — every streamed and terminal
output item's ID, kind, position and text length, never its text. It does not enable
`RUST_LOG`, capture prompts, tool arguments/results, credentials, or remote error
text, and it does not change command stdout or TUI rendering. These files are
operational diagnostics, not conversation history or semantic turn events.
One background writer preserves record order and drains at command shutdown.
If the disk falls behind, the queue retains the newest records that fit in
256 KiB, the size of the ring.
A turn's tool call refused before dispatch, because its name was not offered for
that request and phase or because a `pre_tool` hook denied it, failed or returned
an invalid rewrite, leaves one `kuru.tool` record. That record carries the
`admission` operation and the tool category and status only, never the tool
name, arguments or a hook's reason.
For native provider requests, debug records pair the local input-token estimate
and final body byte length with the provider's reported input and cached subset;
they do not record the request body or imply that a matching prefix was cached.

## Operation metrics

Use `/metrics` for a table or `/metrics json` for a versioned snapshot.
Interactive chat, `run`, `dream` and `serve` also accept `--metrics text` or
`--metrics json` for a final report on standard error. For instance,
`kuru run "hello" --json --metrics json` keeps the answer on standard output.
Look for the report line with `"scope":"current_harness"` among any other
standard-error messages.

Kuru sums `count` and whole milliseconds (`elapsed_ms`) by `name` and `outcome`
for new turns (`turn`), tool receipts (`tool_call`), logical completions
(`provider_request`), additional native completion sends (`provider_retry`) and
consolidations (`dream`). Overlapping durations can exceed wall time. Settled
work across session switches counts, and an exact replay adds no work. These
in-memory totals survive diagnostic rotation and reset on the next invocation.
The usage ledger and `/cost` provide token and price information, the turn
journal supports safe retry and `kuru doctor` checks installation health.
See the [metric definitions](../apps/kuru-docs/reference/commands.md#operation-metrics)
and [version 1 JSON schema](../apps/kuru-docs/public/metrics.v1.schema.json).

# Working during a turn

You can keep writing while Kuru works. A detail you remember now can
change the answer in progress or start a new turn.

## Choose when to send

| What you type next | Default key | When Kuru uses it |
| --- | --- | --- |
| “Keep it short.” | **Enter** | At the next model request in this turn. |
| “How do I change modes?” | **F9** | In a separate turn after this one. |

Requests and tool calls already in progress finish normally. The mode picks
from parts already due to receive a request. The same turn limits apply.
If the turn finishes before your addition reaches a model, it goes first,
ahead of messages queued with **F9**. During other work, including a dream
or compaction, either key queues a separate turn.

Use **Alt+Enter** for a new line in your draft. In the numbered list,
`join` marks a message waiting to enter the current turn and `next` marks
a separate turn. If the queue includes messages from other clients,
Kuru shows the order and sender IDs, with `+` beside additions. Other
clients’ drafts stay private.

An added message passes the usual pre-turn check. A denial shows its reason
and returns the original text to your draft while work continues. On a
rewrite, the model receives the replacement and `you · added` shows your
original wording. Session history, exact retry and export keep additions in order.

## Edit a waiting message

Press **Alt+J** or **Alt+K** to select the next or previous entry above
your draft.

- **Alt+E** puts the selected message before your current draft. To take
  back a command, start with an empty draft.
- **Alt+D** discards the selected message.

The draft and waiting entries share the 128 KiB limit, including the
newlines needed to restore them. Review prompts take priority over queue keys.

A successful result, including a limited answer, starts the next entry.
Each goes through the usual history, command, instruction and permission
checks. Local help, status, configuration, roster and cost views, `/copy`,
`/theme` and `/quit` run immediately. Other picker and session commands leave the draft in
place with an explanation. Other commands wait, so a queued model,
effort or mode change applies to later turns. Cancellation, failure, a
session change or a session picker opening returns messages ahead of the draft
and lists withdrawn commands separately. Quitting reports how many entries
were unsent. The queue disappears on exit or a crash.

## Check a file read

Press **F6** to select the next call or **Shift+F6** to go back.
Press **F7** to expand the call. Check who read the file and what it
contained. A different part may give the reply. Press **F7** again to
close the details.

**F8** requests a stop for the selected running parallel read. Other
calls and the turn continue. **Escape** cancels the whole turn. A
finished call keeps its own result. Each card distinguishes a cancelled
call, a proposal that never started and an unknown outcome after dispatch.
Check an uncertain effect before repeating it. Private results stay with
the calling part in that session.

Tool details are temporary. While Kuru is idle, use `/drivers` to
[inspect the latest recorded reply](usage.md#what-shaped-a-reply).

## Review a tool request

Read the operation, redacted preview and exact scope above your draft.
Use **Up** and **Down** to scroll. You can keep editing, but the decision
keys below answer the request immediately. Finish the review before sending.

| Default key | Decision |
| --- | --- |
| **1** or **Alt+1** | Allow this request once. |
| **2** or **Alt+2** | Allow this scope for the session. |
| **3** or **Alt+3** | Remember this grant across sessions. |
| **4** or **Alt+4** | Deny this request. |

You can also click an enabled choice in a tool request or workspace
instruction review. Press and release the primary mouse button on the
same choice. Dragging, resizing the terminal or switching requests cancels
the click. An unavailable option stays disabled. If the window says
**Enlarge to decide**, make it larger to see the full list.

A grant can cover one project file or an entire tool. If redaction or
shortening hides part of the scope, you can allow the request once or
deny it. Press **F5** or type `/permissions` to inspect grants. Select a
grant with **Up** or **Down**, scroll its scope with **PgUp** or **PgDn**,
and press **Delete** to revoke that grant. Pending replies belong to the
foreground operation. Kuru discards them on cancellation, completion or shutdown.

The [automatic reviewer](configuration.md#automatic-review) can approve or
deny eligible default requests once. Type `/permissions explicit` to handle
unresolved actions yourself, or `/permissions auto` to switch back. You can
switch during a turn. A change cancels a pending review.

In **F5**, use **Tab** and **Shift+Tab** or click **Grants**, **Review** or
**History**. On **Review**, select a row and press **Enter**. Guidance has
a private editor. **Ctrl+U** clears the draft, **Enter** saves it and **Esc**
discards changes. **Reviewer** opens the list of services and
[local model controls](configuration.md#optional-local-reviewer).
Press **Esc** to return to Review. Use **F2** to confirm switching to Jev,
downloading or removing a model, or opting into host shell review after
reading the warning. Approved shell commands run
[unrestricted by default](configuration.md#shell-profiles). History keeps
recent decisions for this session. Press **Delete** there to clear them.

Type `/help keys` for your shortcuts or see [terminal controls](usage.md#terminal-controls).

## Terminal design

The header shows your project, session, profile and active mode as space
allows. Press **F4** to preview a mode. On a wide screen each question
sits beside its reply. The side column shows the corresponding calls
and token counts. With less room, a long prompt or an expanded call,
Kuru stacks the exchange in reading order. Scroll once to move the
question, answer and tool details together.

A long prompt shows a preview. Click its hidden line count to expand it
or **Collapse** to fold it again. **Alt+8** toggles the selected prompt
or the last foldable prompt in view. Search reveals a hidden match and
copying still uses the full public message. Click **↓ Latest** or press
**Ctrl+Page Down** to return to live output from an earlier page.

The status line carries active work, elapsed time, cancellations, failures and
brief saved-setting confirmations. It stays quiet on an untouched welcome screen.
The composer shows the model, effort and permission controls beside their
shortcuts. Its meters show the last prepared request’s context estimate,
window provenance and session cost estimate. The active request also reports
the sizing method and actual omissions. An unknown price reads as
`cost unknown`. Very narrow terminals abbreviate the meters. Token counts
collapse to thousands and an assumed window keeps a `~` marker.
`/cost` separates known usage from incomplete reports and API-equivalent
estimates, and names any priced terms an incomplete estimate could not apply.

Kuru uses standard terminal glyphs, including braille dots, for the drawings.
Names and actions have text labels even with color disabled.

## When you switch windows

A terminal that reports focus loss gets one bell when a new turn finishes
or asks for permission or workspace instruction review. On Unix, recognized
kitty, Ghostty, iTerm2 and WezTerm sessions can also request a desktop popup
reading “Kuru is ready”. A tmux session needs focus reports and a forwarding
path to the outer terminal. Without focus reports the session stays quiet.

Set `ui.notifications` to `desktop` (default), `bell` or `off`.
The window title stays independent of that choice. Kuru shows a sanitized
session ID where a direct Unix title stack or native Windows console can
restore the previous title. See [terminal notifications and titles](configuration.md#terminal-notifications-and-titles)
for supported terminals and forwarding details.

## Accessibility

### Read chat in scrollback

Start `kuru --plain` from an interactive terminal. The first line confirms
plain mode and names the setting that selected it. To keep it on, use
`KURU_PLAIN=1` or set `plain = true` under `[ui]` in your personal
`config.toml`. The flag wins, then the environment (`0` switches it off),
then your personal choice. See [plain terminal settings](configuration.md#plain-terminal).
For pipes and scripts, use `kuru run PROMPT`.

The terminal keeps a reading history of speakers, settled responses, visible
thinking summaries, tool outcomes and notices. Work stays quiet between updates.
There is no canvas, colour or animation. You can keep editing a draft while a
response arrives. Consider who can read your scrollback before opening a private
review.

- At **You>**, send an empty line for controls such as Model, Effort and
  Framework. Type `/sessions` to choose a conversation.
- At **Choice>**, type the number beside the action you want and press
  **Enter**. Read the full scope before approving a tool. The numbers and
  Enter stay the same if you change the approval shortcuts or send key.
  Type the number directly. Kuru ignores choices marked as bracketed paste.
  On Windows and terminals such as `TERM=dumb` that send pasted text as
  keystrokes, a pasted number and Enter can confirm a choice.
  If the options change while you're typing
  or a review interrupts a draft, press Enter to clear the unfinished choice
  and choose again. The draft stays available after the review.
- Press **Tab** after a partial slash command to see numbered suggestions.
  Fill the command before sending it. The prompt shows a replacement key
  if you changed this shortcut.
- To answer a question or edit a private note, choose its edit option.
  Follow the prompt to return to the review, then choose a numbered action.
- **Ctrl+C** interrupts active work or quits. Notifications still follow
  the [focus and sound settings](configuration.md#terminal-notifications-and-titles).

### Change keyboard shortcuts

The key tables in this guide list the defaults. Type `/help keys` in a session
to read all current keyboard actions, alternate keys and their source.
Actions belong to the screen that has focus. Ctrl+R searches earlier prompts
in the composer and restores a removed session in the sessions list.
Ctrl+C stays available to interrupt work or quit. Reading key help stays local.

Run `/keybindings` while idle to open `keybindings.toml` in your
editor (`VISUAL` or `EDITOR`). On first use Kuru writes every default binding
to a new file. It leaves an existing file intact for you to edit.
**Restart Kuru after saving.** A running session keeps its original
shortcuts, including the answers to permission requests.

The file lives beside your personal `config.toml`. Kuru uses
`$XDG_CONFIG_HOME/kuru` if set, otherwise `~/.config/kuru` on Unix or
`%APPDATA%\kuru` on Windows. Starting Kuru in your home directory keeps those personal bindings.
Project files under `.kuru` and `--config` cannot supply keyboard shortcuts.

Each section names a screen. Each list replaces all the shortcuts for one
action. Delete a line to return that action to the default.

```toml
[composer]
send = ["Ctrl+T"]

[navigation]
model = ["Ctrl+L"]

[approval]
once = ["7", "Alt+7"]
deny = ["0", "Alt+0"]
```

Use one to four distinct shortcuts per action. Combine `Ctrl`, `Alt` or
`Shift` with a letter, digit or named key such as `Enter`, `PageUp` or
`F4`. Choose keys your terminal can send. Ctrl+C stays reserved.
Typing areas need letters, digits and spaces for input. Explicit confirmations
such as submitting a question need a function key or a Ctrl or Alt shortcut.

Kuru reads the personal file once when starting an interactive session.
An invalid binding, conflicting shortcut or empty answer list stops startup
with the file and entry to correct. Edit it directly or move it aside to
recover the defaults. Use `/help keys` to see active bindings and their source.

A symlink to your personal settings directory is supported. Kuru checks
the resolved directory and refuses linked key files. Shift held during
Backspace or Delete keeps the usual text edit unless you bound that
exact combination. Ctrl+F while browsing prompt history keeps the
recalled draft and opens transcript search.

Set `KURU_REDUCED_MOTION=1` to pause ornamental animation. Work status
still updates. Set `NO_COLOR=1` to turn off color. Labels and keyboard
controls stay available.

The [example](../apps/kuru-docs/public/keybindings.toml) and
[schema](../apps/kuru-docs/public/keybindings.v1.schema.json) cover the
same names as `/help keys`. The file is capped at 64 KiB. Kuru rejects
linked files and paths through project `.kuru` or private data directories.

## Conversation controls

The header names the active profile. `/profile` lists choices and
`/profile NAME` changes the next turn's instructions. The session stores
the selected name and a fingerprint of its wording and origin. A new
session starts with the project's last choice.

`/exercise` lists any guided exercises in the active mode. The built-in
modes have none. On explicit `/exercise NAME` opt-in the top row shows
the current step, turn count, **Ctrl+Q** and `/exercise exit` even when a
picker is open. On very small screens the shortcut takes priority. Ctrl+Q
leaves the draft alone and also works through overlays. Use the command
if your terminal intercepts Ctrl+Q.

Leaving during a turn cancels it. The session keeps its last recorded
step and end reason as well as its existing history, notes and focus.
A resumed exercise continues at its recorded step. A change of mode ends
it. Kuru uses psychological frameworks as software interpretations with
no claim of sentience or clinical treatment.

## Framework portraits

| Framework | Geometry | Meaningful content |
| --- | --- | --- |
| IFS | Two bands that meet | Parts can form an alliance |
| Polyvagal | Three nested curves | Connection, mobilization, conservation |
| Freudian | Three bands meeting at a point | Desire, reality, standards |
| Jungian | Overlapping loops | Patterns, shadow and shared memory |
| Transactional | Two paths and a crossing with an open return | Question, reply and one repair |
| Dialogical | Four curves and a short connecting stroke | Positions and coalitions |

File-backed modes use their own title or file ID and show the actual members
and links. An unrecognized identity displays “Unknown mode” with a neutral
diamond. It keeps the current members visible. A fresh session still starts
in IFS unless a configured, saved or requested mode takes precedence.

At rest, a faint highlight moves through fixed dots over 24 seconds.
Typing leaves that clock alone. During a turn, a route names the
participants in an observed exchange. The drawing illustrates the mode.
The names, activity, relationship membership and message endpoints
come from Kuru’s runtime.

A completed reply shows its speaker or relationship and the reported
input and output tokens. Kuru identifies tool-call and peer-round limits
separately. An empty model response gets its own outcome. An older
limited result without a stored cause shows an unspecified legacy limit.

`● you` identifies a message you sent. Replies from peers and relationships
start with `◆` even with colors disabled. A historic peer named `user` still
appears as `◆ user`. A part's name cannot turn its reply into a runtime notice.

Saved and reloaded replies, including older pages, restored sessions and search
results, carry the same speaker name as the live reply: a part's name, or a
relationship's kind and member names. They follow later part renames and
framework switches. The exception is a speaker the roster no longer lists: a
part, or a relationship that has been removed, shows the first 16 characters of
its identity, and a live reply changes to that when its relationship is removed.
Private peer messages and state notes stay out of the activity feed.
Where available, the prompt shows its turn number and recorded admission
time. A trailing `Z` means UTC.

Where space permits, the welcome screen shows up to three recent conversations
from this checkout. Each row shows the session's framework and a short preview
of its last public prompt. The time in UTC (such as `14:32Z`) comes from that
prompt when recorded. Older or textless entries can lack a time or preview.
Click the title or prompt to resume that session with your draft intact.
Kuru checks that the session can still be opened. For the full list, use
`/sessions`. **Ctrl+R** still recalls a prompt into the editor.

In a wide conversation, the side column uses available space to show
the roster and its activity. **Ctrl+P** opens the parts panel while idle.
During a turn, use `/parts` to inspect the active roster.
The numbered editor expands for wrapped or multiline drafts, then scrolls
to follow your caret. Very small terminals retain the editable draft.

The toolbar uses ↵ for Enter. Type `/` to open a scrolling list above the
composer. The leading › marks the selected command even without colour. Up and
Down move the selection, Tab fills it and Escape closes the list. When you
type an argument, look above the draft for the remaining usage. See
[terminal controls](usage.md) for how Enter handles incomplete commands.

Type `@` at the start of the draft or after whitespace to browse project
names. The file picker shows indexing progress, file and directory labels,
the selected row, no matches and any omissions, unreadable entries or
truncation. Type a few letters in order, use Up or Down to move, and press
Enter or Tab to insert only the path. F10 includes ignored entries alongside
hidden files. Links, protected names, private state and denied paths stay
hidden. An ask rule still applies when a part later reads the file.
Escape leaves a literal `@` and the rest of the draft in place, even during
work. Bracketed paste keeps the text literal. On Windows a pasted `@` can
open the picker. See [mention a project path](usage.md#mention-a-project-path).

On Windows, the terminal backend does not deliver atomic paste events, so
pasted text arrives as typed keys. Characters missing from your keyboard
layout, such as curly quotes, dashes, combining accents and emoji, are kept
whether you paste them or enter them another way. A key you hold down acts
once for each repeat that Windows reports. In a console that runs with higher
privileges than Kuru, such as one opened as administrator, an occasional
repeat can be lost.

Pickers filter by typing or paste, mark the current value and scroll the selection
into view. The framework picker previews geometry before committing a change;
other modes show the members defined by the selected profile. A diamond marks a project mode.
No-match results remain editable. Model, effort and framework pickers need
an idle terminal.

Use `/config` even during a turn to compare launch settings with current
selections. To save a setting, wait until idle and use, for example,
`/config set model "custom name"` or `/config set mode ifs --project`.
Kuru reports the file edit and the live switch separately. If a picker
choice will be overridden at launch, the message names the source.
See [saving choices](configuration.md#saving-choices-in-a-file).

F1 or `/theme` previews the highlighted palette across the whole screen.
Enter keeps it for this run and Escape restores the previous colors. Use
`/theme NAME` to apply a choice directly. This works during a turn and
keeps the draft, caret, paste chips and queue intact. A new review closes
the preview. See [terminal presentation](configuration.md#terminal-presentation)
for user files, automatic background detection and limited-color fallbacks.

## Reading Markdown

Your messages, replies and the provisional draft preserve source line breaks,
list numbers and backslash escapes. Headings, quotes, rules, nested bullets,
numbered lists and task boxes give the text structure. Use paired asterisks or
underscores for emphasis and bold, double tildes for strikethrough and backticks
for inline code. Indented and fenced code stays literal. The draft shows code
as soon as the opening fence line arrives. Partial markers and text cut off
from an opening block can remain plain until the next clear boundary.

Pipe tables use a header and a divider row with at least three dashes per
column. Long cells wrap. When columns would become too narrow, each record
appears as a list of fields labelled by the headers. If the header line exceeds
256 bytes, a numbered legend shows the full headings once and each stacked
record uses the same column numbers. Search still matches
the original source, including markup and link destinations.

Kuru uses [OSC 8 links](https://iterm2.com/feature-reporting/Hyperlinks_in_Terminal_Emulators.html)
for simple HTTP and HTTPS destinations on recognized, directly attached
terminals such as iTerm2, WezTerm, kitty, Ghostty, Windows Terminal and the
VS Code terminal. Use your terminal's link-opening gesture with mouse capture
enabled. Unknown terminals and multiplexers show the destination beside the
label unless the two match. Links with embedded credentials, misleading
address labels or unsupported schemes stay inert.

Expand a [web search](protocols.md#hosted-web-search) card with F6 and
F7 to inspect the source addresses. Only a checked address can become
a link. Its visible text matches the destination. Kuru renders titles
and answers literally, including any embedded Markdown.

Help, settings, status messages, errors and notices remain literal.
HTML, mathematical notation, diagrams, images and footnotes keep their source
text. Session exports and headless output retain the original messages.

### Background commands

Use `/jobs` in the owning terminal to list the session's background
commands. Copy one full ID into `/jobs ID` for new redacted output or
`/jobs stop ID` to stop the owned process tree. These controls work
while a model responds and require no model call. Your output stays
local. If cleanup is unconfirmed, check the status again before
repeating work. Switching sessions or exiting stops running jobs.

### Public questions

An acting part can use `ask_user` to ask for a decision. The **Public
question** panel shows the part and the question. Enter your answer,
review all pages with Page Down and Page Up, then press F9 to send.
Esc or Ctrl+D dismisses the question. Ctrl+C interrupts the turn. The
question waits for your response without a timeout. Your draft stays
in the composer.

The asking part receives your answer or dismissal during the same turn.
Kuru saves the part's name, question and outcome in the public transcript.
Other parts see them according to the mode's public history rules.
Answers stay out of composer recall and cannot approve a tool or run a
command. Never enter passwords or keys. [MCP questions](protocols.md#mcp-questions)
have a separate private panel.

### Image attachments

Alt+I opens a project path field and lists the images on the current
draft, in order. Press F2 in that panel to attach an image from the
desktop clipboard. Normal text paste still inserts text. If the clipboard
is unavailable, enter a project path. Enter attaches a file and later sends the prompt.
Use F9 for both actions on Windows, where pasted returns can look like
keystrokes. The selection shows names, dimensions and reductions.
Press ↑ or ↓ and Delete to remove one, or Esc to return to the draft.
An unsupported file leaves the prompt and earlier selections intact.

Use an idle plain prompt. Image attachments stay out of shell drafts,
slash commands and MCP inclusions. The terminal shows a placeholder for
each sent image. Recalled text and text returned from the queue need
a fresh selection. The terminal prompts you to reattach images. Review
the [image formats and limits](usage.md#attach-an-image) before sending.

### Shell drafts

A leading `!` offers a shell command only in the idle interactive composer.
Press Enter on macOS or Linux, or F9 on Windows. The Windows console can
deliver a pasted return as a key, so Enter inserts a newline there.
A busy shell draft stays editable. It cannot enter the waiting queue.
Headless input, slash commands, skills and generated text never dispatch
this escape.

The standard shell permission check applies, including deny, ask and
stored grants. Choose Once to keep later requests separate. Esc cancels
review or execution. A completed command appears as user evidence with
its exit status, standard output and standard error. Only recognizable
secrets are filtered. See [command authority and history](usage.md#run-your-own-command)
for environment and cleanup limits. `/shell-profile` reports the current
[shell profile](configuration.md#shell-profiles), unrestricted by default.
While idle, append a profile name to change it for this session.

### External editor

Ctrl+O works while the composer is idle and no picker, recall, search or
approval owns input. Kuru stops reading keys, releases the screen and gives
the editor the full draft in a private temporary file. It restores input,
mouse preference and the display when the program finishes. A changed save
is one undoable edit. It stays in the composer until you send it.

Kuru chooses `VISUAL`, then `EDITOR`, then Notepad on Windows or `nano` or
`vi` on Unix. [Editor setup](usage.md#edit-and-recall-prompts) covers
arguments, waiting for a graphical editor and privacy.

### Selection and terminal clipboard

Click targets come from the completed frame. A bar marks the selected public
message even with color and motion disabled. Click a turn number, speaker
or token count to inspect the exchange in place. Click the same target again
or press Escape to dismiss the detail. Tool card headers still toggle the card.

On wide screens, click a name in the parts sidebar to highlight that part,
see its role and read a short excerpt of its latest public reply in this
session. Shared replies name the joint speaker. Looking up older replies
keeps your reading position, draft and conversation focus intact.

Composer clicks reuse the grapheme and wrapping rules used for keyboard
movement. Shift-click extends a selection from the existing anchor or
the caret. A compact paste treats each edge as a caret position.

Click a toolbar setting to open its picker, then click a visible row to
apply it. Click a file name to insert its path, or a command suggestion to
fill the composer. The **send**, **join** and **queue** buttons use the
same rules as their displayed keys, including any personal remapping.

Click a waiting message to select it, then click **edit** to bring it back
to the composer or **discard** to remove it. If that entry has already
moved on, the click leaves the next message alone.

The clipboard writer accepts one bounded source text on an explicit request.
It reports only the handoff to the terminal. Native selection remains available
through mouse release. See [Select and copy](../apps/kuru-docs/reference/commands.md#select-and-copy)
for shortcuts, limits and fallbacks.

### Reading fenced code

Put the language on the opening fence to distinguish keywords, strings,
comments and other tokens. This example selects Rust.

````markdown
```rust
let answer = "hello"; // a greeting
```
````

Kuru recognizes Rust (`rs`), Python (`py`), JavaScript (`js`), TypeScript
(`ts`), JSX, TSX, Go, Java, Kotlin, Swift, C, C++ (`cpp`), C# (`csharp`),
Ruby, PHP, SQL, shell (`sh`, `bash`), PowerShell (`pwsh`, `ps1`), JSON, YAML
(`yml`), TOML, HTML, XML, CSS, Markdown (`md`), Dockerfile, Makefile and diff.
Labels are case-insensitive. The built-in scanner recognizes common syntax
and can approximate unusual dialects. It never runs the code.

An open draft uses its retained language label as soon as the opening line
is complete. Missing or unknown labels, an opening outside the retained draft,
unclosed settled blocks and blocks over 64 KiB or with a line over 4 KiB stay
readable without token colors. Inline and indented code keep their usual style.

The [palette](configuration.md#terminal-presentation) accepts `comment`,
`keyword`, `string`, `number`, `type`, `function`, `variable`, `operator` and
`punctuation`. Nonempty `NO_COLOR` or a terminal without color support
disables token colors. Wrapping, search and text stay the same.

## Motion and rendering

Motion stays on by default: ambient frames are capped at 4 FPS and factual work
indicators at 12.5 FPS. Editing does not accelerate animation. Terminal focus reporting
pauses decoration in background panes. `KURU_REDUCED_MOTION=1` provides a static
startup accessibility override; useful work status and elapsed seconds still
update. Animation never changes the draft or caret.

`apps/kuru-tui/src/ui.rs` maps events and input to view state and a supplied animation
clock. `ui/render.rs` draws layout, text and controls. `ui/scene.rs` draws the
portraits from that state. Rendering never accesses providers or private memory.
The terminal uses pulldown-cmark offsets for inline styles. One layout path
counts, searches and draws rows. The viewport caches item heights and Markdown restart points for the
current window, including the active table header or fence when needed.

Public paging validates the selected session's complete predecessor metadata
chain once for an unchanged committed cut. A small view-local proof remembers
only exact totals and continuation coordinates from two pages, so following
older pages or searching sequentially reads bounded page metadata and bodies.
Every request still checks the actual selected revision; stale or unknown
continuations retain the full validation path. The initial proof remains linear
in turn count. Returning toward newer evicted pages can still repeat prefix
pages; this is not a constant-time random-access transcript.

## References and review

OMP's [semantic theme colors](https://github.com/can1357/oh-my-pi/blob/main/packages/coding-agent/src/modes/theme/schema.ts),
[animated loader](https://github.com/can1357/oh-my-pi/blob/main/packages/tui/src/components/loader.ts)
and [status line](https://github.com/can1357/oh-my-pi/blob/main/packages/coding-agent/src/tui/status-line.ts)
informed the use of semantic accents and small purposeful motion.
[OpenCode](https://github.com/anomalyco/opencode) and
[Crush](https://github.com/charmbracelet/crush) informed the study of open terminal
layouts and a stronger wordmark. Kuru's portraits and palette are original code.

Run the visual suite to inspect the rendered cells and compare frame costs.

```sh
KURU_VISUAL_ARTIFACTS=/tmp/kuru-visual mise exec -- cargo test -p kuru --test visual --locked
mise exec -- cargo test -p kuru --test visual --locked frame_cost_profile -- --ignored --nocapture
```

The first command writes HTML and text review artifacts. The second explicitly
runs the machine-dependent frame-cost profile, excluded from timing assertions
in normal tests. See [the verification record](verification.md) for measurements.

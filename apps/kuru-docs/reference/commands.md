<script setup>
import { withBase } from "vitepress";
import ShortcutSearch from "../.vitepress/theme/ShortcutSearch.vue";
</script>

# Commands & shortcuts

Run `kuru --help` for the installed CLI's options, or `/help` inside the terminal. With no subcommand, `kuru` opens the chat interface.

## Terminal keys

See [accessibility](#accessibility) to change your shortcuts or turn off color or motion.

These tables list the default shortcuts. Use `/help keys` for the active
shortcuts grouped by screen, including alternate keys. For example,
Ctrl+R searches earlier prompts in the composer and restores a removed
session in the sessions list. Ctrl+C always cancels active work or quits.

<ShortcutSearch>

| Key                                                                      | Action                                                                          |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------- |
| <kbd>Enter</kbd> (↵)                                                     | Send, join a running turn, queue during other work or accept a selection        |
| `!command` while idle                                                    | Run your command with Enter on Unix or F9 on Windows                            |
| <kbd>F9</kbd> during work                                                | Queue a separate turn                                                           |
| <kbd>Alt</kbd>+<kbd>J</kbd> / <kbd>Alt</kbd>+<kbd>K</kbd>                | Select the next / previous queued entry                                         |
| <kbd>Alt</kbd>+<kbd>D</kbd>                                              | Discard the selected queue entry                                                |
| <kbd>Alt</kbd>+<kbd>E</kbd>                                              | Return the selected queue entry to the composer for editing                     |
| <kbd>Alt</kbd>+<kbd>Enter</kbd> or <kbd>Shift</kbd>+<kbd>Enter</kbd>     | Insert a newline                                                                |
| <kbd>Left</kbd> / <kbd>Right</kbd>                                       | Move one displayed character (grapheme)                                         |
| <kbd>Ctrl</kbd>+<kbd>Left</kbd> / <kbd>Ctrl</kbd>+<kbd>Right</kbd>       | Move one word backward or forward                                               |
| <kbd>Alt</kbd>+<kbd>Left</kbd> / <kbd>Alt</kbd>+<kbd>Right</kbd>         | Move one word backward or forward                                               |
| <kbd>Alt</kbd>+<kbd>B</kbd> / <kbd>Alt</kbd>+<kbd>F</kbd>                | Move one word backward or forward                                               |
| <kbd>Ctrl</kbd>+<kbd>Backspace</kbd> / <kbd>Ctrl</kbd>+<kbd>Delete</kbd> | Delete the previous / next word                                                 |
| <kbd>Alt</kbd>+<kbd>Backspace</kbd> / <kbd>Alt</kbd>+<kbd>Delete</kbd>   | Delete the previous / next word                                                 |
| <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Alt</kbd>+<kbd>D</kbd>               | Erase the previous word / erase the next when the queue is empty                |
| <kbd>Home</kbd> / <kbd>End</kbd>                                         | Go to the line boundary. Add <kbd>Ctrl</kbd> for the whole draft                |
| <kbd>Shift</kbd> with a movement key                                     | Extend the draft selection across characters, words or rows                     |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd>              | Undo / redo a draft edit                                                        |
| <kbd>Ctrl</kbd>+<kbd>Q</kbd> during an exercise or procedure             | Leave the displayed activity and cancel any active turn                         |
| <kbd>Ctrl</kbd>+<kbd>O</kbd> while idle                                  | Edit the draft in an external editor                                            |
| <kbd>Ctrl</kbd>+<kbd>X</kbd> with selected text                          | Cut that text to the terminal clipboard                                         |
| <kbd>Up</kbd> / <kbd>Down</kbd>                                          | Move by displayed row. Press Up at the top while idle to browse project prompts |
| <kbd>Ctrl</kbd>+<kbd>R</kbd>                                             | Search submitted project prompts. Repeat to cycle matches                       |
| <kbd>Escape</kbd> during prompt search                                   | Restore the unsent draft                                                        |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> on a paste chip                             | Expand or compact its display                                                   |
| <kbd>Ctrl</kbd>+<kbd>X</kbd> on a paste chip without a selection         | Remove exactly the pasted text                                                  |
| <kbd>Ctrl</kbd>+<kbd>P</kbd>                                             | Inspect parts while idle (`/parts`)                                             |
| <kbd>Ctrl</kbd>+<kbd>N</kbd>                                             | Choose whose notes to inspect while idle                                        |
| <kbd>Alt</kbd>+<kbd>I</kbd>                                              | Manage images attached to the draft                                             |
| <kbd>Alt</kbd>+<kbd>V</kbd>                                              | Start or finish voice dictation                                                 |
| <kbd>F6</kbd>                                                            | Bring the next tool card into view                                              |
| <kbd>Shift</kbd>+<kbd>F6</kbd>                                           | Bring the previous tool card into view                                          |
| <kbd>F7</kbd>                                                            | Expand or collapse the selected tool card                                       |
| <kbd>Shift</kbd>+<kbd>F7</kbd>                                           | Reveal retained output or read the next checked diff page                       |
| <kbd>F1</kbd>                                                            | Preview themes, including while work continues                                  |
| <kbd>F5</kbd>                                                            | Review permissions and grants (`/permissions`)                                  |
| <kbd>1</kbd> or <kbd>Alt</kbd>+<kbd>1</kbd> during approval              | Allow once after reviewing the request                                          |
| <kbd>2</kbd> or <kbd>Alt</kbd>+<kbd>2</kbd> during approval              | Allow this scope for the session when available                                 |
| <kbd>3</kbd> or <kbd>Alt</kbd>+<kbd>3</kbd> during approval              | Remember this grant across sessions when available                              |
| <kbd>4</kbd> or <kbd>Alt</kbd>+<kbd>4</kbd> during approval              | Deny the request                                                                |
| Click during approval                                                    | Choose an enabled tool permission or workspace instruction answer               |
| <kbd>F8</kbd>                                                            | Stop the selected running parallel read and let the rest of the turn continue   |
| <kbd>F2</kbd>                                                            | Choose a model                                                                  |
| <kbd>F3</kbd>                                                            | Choose reasoning effort                                                         |
| <kbd>F4</kbd>                                                            | Choose a framework (`/mode`)                                                    |
| Type or paste in a picker                                                | Filter its choices                                                              |
| <kbd>Escape</kbd>                                                        | Close suggestions or a picker, then cancel active work                          |
| <kbd>Ctrl</kbd>+<kbd>C</kbd>                                             | Cancel work; quit while idle                                                    |
| <kbd>Page Up</kbd> / <kbd>Page Down</kbd>                                | Read older/newer public transcript pages; return to the tail at the newest edge |
| <kbd>Alt</kbd>+<kbd>8</kbd>                                              | Expand or collapse a long prompt                                                |
| <kbd>Ctrl</kbd>+<kbd>Page Down</kbd>                                     | Jump to the latest message and follow new output                                |
| Mouse wheel                                                              | Scroll the public transcript (enabled by default)                               |
| Click                                                                    | Use a shortcut, pick a row, inspect a turn or part, or move the caret           |
| <kbd>Shift</kbd> + click                                                 | Extend the draft selection from its anchor or the caret                         |
| <kbd>F11</kbd>                                                           | Enter or leave message selection                                                |
| <kbd>Up</kbd> / <kbd>Down</kbd> in message selection                     | Select an older or newer public message                                         |
| <kbd>Enter</kbd> / <kbd>Escape</kbd> in message selection                | Copy the selected text to the terminal clipboard or clear the selection         |
| <kbd>Alt</kbd>+<kbd>Y</kbd>                                              | Copy the selection or latest settled reply to the terminal clipboard            |
| <kbd>F12</kbd>                                                           | Release the mouse for native selection or retake it                             |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>                                             | Find literal, case-sensitive text in the saved public transcript                |
| <kbd>Enter</kbd> / <kbd>Escape</kbd> in find                             | Visit the next match / restore the previous reading position                    |
| <kbd>Tab</kbd> / <kbd>Shift</kbd>+<kbd>Tab</kbd>                         | Fill and cycle command names or local argument values                           |

</ShortcutSearch>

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
  If an approval or question interrupts a draft, or the options change while
  you're typing, press Enter to clear the unfinished line and choose again.
- Press **Tab** after a partial slash command to see numbered suggestions.
  Fill the command before sending it. The prompt shows a replacement key
  if you changed this shortcut.
- To answer a question or edit a private note, choose its edit option.
  Follow the prompt to return to the review, then choose a numbered action.
- **Ctrl+C** interrupts active work or quits. Notifications still follow
  the [focus and sound settings](configuration.md#terminal-notifications-and-titles).

### Change keyboard shortcuts

Run `/keybindings` while idle to open `keybindings.toml` in your
[editor](#use-your-editor). On first use Kuru writes every default binding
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

Download the <a :href="withBase('/keybindings.toml')" download>example keybindings.toml</a>
or the
[keybindings schema](/keybindings.v1.schema.json) for your editor.

## Edit a draft

Hold <kbd>Shift</kbd> while moving the caret. The selected text appears in
reverse video, including with color disabled. Type or paste to replace it,
press <kbd>Delete</kbd> or <kbd>Backspace</kbd> to erase it, or press
<kbd>Escape</kbd> to clear the selection. <kbd>Alt</kbd>+<kbd>Y</kbd> copies
it. A cut removes the selection after Kuru sends the
[clipboard request](#select-and-copy). Delivery is unconfirmed. You can undo
a cut. <kbd>Ctrl</kbd>+<kbd>C</kbd> still cancels or quits.

Undo groups typing and erasing by word. A paste, chip removal, completion or
recalled draft is one step. Kuru keeps up to 64 steps and 1 MiB of text in
each direction. Submitting, switching sessions or bringing waiting input back
to the composer resets these steps. Some terminals intercept modified keys.
Try <kbd>Alt</kbd>+<kbd>B</kbd> and <kbd>Alt</kbd>+<kbd>F</kbd> if modified
arrows are unavailable. A terminal that sends <kbd>Ctrl</kbd>+<kbd>H</kbd>
deletes the previous word.

A bracketed paste of at least 512 bytes or three line breaks appears as a
compact chip. Selecting across it includes its literal text. An edit, copy or
cut that touches hidden text first expands it for review. Repeat the action
to continue. With no selection, <kbd>Ctrl</kbd>+<kbd>X</kbd> at a chip removes
that paste directly.
The draft and queued text share 128 KiB, including the line breaks needed
when messages return to the composer. An oversized paste is
rejected in full, leaving the draft unchanged.

Paste chips and whole-block rejection require bracketed-paste events, currently
received on Unix. Windows receives console keystrokes and cannot identify an
atomic paste block. Review multiline input before sending it.

## Run your own command

Type `!git status --short` in an idle composer and press <kbd>Enter</kbd>
on macOS or Linux. On Windows press <kbd>F9</kbd>. A return from the
Windows console stays in your shell draft so pasting cannot submit it.
Busy shell drafts never queue. Headless and custom prompts cannot invoke
the escape.

The usual [shell permissions](./tools#shell-authority) apply. Deny blocks
the command. Choose Once for this request only. Session and Always may
also authorize later requests from parts. Press <kbd>Esc</kbd> to cancel.
Kuru stops the group or Job it owns. A process that leaves it can survive.

Commands use the project root, closed input and the built-in shell's
limited environment. On [restricted Windows shells](./tools#restrictive-profiles-on-windows),
the project root is the logical location of the initial PowerShell file
commands. Native programs start in the Windows system directory. Commands
skip actor hooks. **The default
[profile](./tools#shell-profiles) is unrestricted.** Kuru records the command, bounded output and exit status as
user evidence without starting a turn. Subsequent prompts may include
that history. Only recognizable secrets are filtered from the command
and output. Keep sensitive data out of both.

## Use your editor

Press <kbd>Ctrl</kbd>+<kbd>O</kbd> while idle to open the entire draft,
including compact pastes. Save and exit to return to Kuru. You can undo
the import with <kbd>Ctrl</kbd>+<kbd>Z</kbd> or review and send the draft
with <kbd>Enter</kbd>.

Kuru checks `VISUAL`, then `EDITOR`, in the environment where you started it.
Use a program name or an absolute path, with arguments if needed. Quote paths
containing spaces. Graphical editors may need a wait option such as
`code --wait`. With neither variable set, Kuru names and opens Notepad on
Windows or `nano` or `vi` on Unix. A project cannot set your editor in Kuru.
The program must stay open until you finish. If a Windows launcher hands
the file to another app and exits, set a command that waits.

Kuru removes its private temporary file after editing. Use a trusted editor
because it runs as you and may save its own history. A failed or interrupted
editor leaves the draft intact. Save plain UTF-8 within the 128 KiB limit.
Kuru preserves both LF and Windows CRLF line endings.

## Recall project prompts

Press <kbd>Ctrl</kbd>+<kbd>R</kbd> while idle and type a case-sensitive
substring. The composer highlights the first occurrence in each matching
prompt. The footer shows the match number and a short session ID, or
`No match`. <kbd>Up</kbd> and <kbd>Down</kbd> move in either direction.
<kbd>Enter</kbd> accepts the match for editing. Press it again to submit.
<kbd>Escape</kbd> restores the draft, caret and paste chips.

Each search or browse starts with up to 32 recent prompts from the current
session, then adds recent prompts from other active sessions in this project.
The window holds up to 128 whole prompts and 512 KiB of text. `limited` means
older entries were left out. Reopen search to pick up new submissions or
changes to the active sessions.

Kuru saves exactly what you submit for a turn, including pasted text and
custom commands before expansion. An addition joins history when it enters
the turn. A queued prompt joins when its own turn starts. Unsent drafts,
built-in commands, retries, scripted turns,
replies and peer messages stay out. The record survives restart even if the
turn later fails or you cancel it. Removing a session hides its prompts from
new searches. Restoring it makes them eligible again. A full project memory
export or backup can include this private history. Project memory purge
removes it from the store. Keep [exports and backups](../concepts/memory)
private.

## Mention a path

Type `@` at the beginning of the draft or after whitespace. Try `@rvbk` to
find `src/river_bank.rs`. Use the arrow keys to choose a file or directory.
<kbd>Enter</kbd> or <kbd>Tab</kbd> replaces the query with the relative path.
Directories end with a slash. Names containing spaces, quotes or non-ASCII
characters appear in double quotes. <kbd>Escape</kbd> keeps your literal
text, even during a turn. Bracketed paste stays literal. On Windows a pasted
`@` can open the picker because the console delivers it as a keystroke.

Hidden entries are included. <kbd>F10</kbd> toggles ignored names. Links,
private state, protected names and explicit read or list denials stay hidden.
The picker flags incomplete results. Reopen it for a fresh scan.
An ask rule allows the name to appear without granting access. Your message
includes just the path. Reading the file still requires a separate tool call.

## Work with waiting input

During a running prompt, press <kbd>Enter</kbd> to add a message at the
next model request. <kbd>F9</kbd> queues a separate turn. During a dream,
compaction or other work, both keys queue ordinary prompts. In the numbered
previews, `join` marks a message waiting to enter the current turn. If the
turn finishes first, those messages run next, ahead of the separate queue.
When another client has a message waiting, the queue shows sender IDs and
order. A `+` beside a number marks an addition.

The current request or tool call finishes normally. A pre-turn hook can
deny or rewrite the message. Denial shows the reason, returns the
original text to your draft and lets the turn continue.
A rewrite changes what the model receives. The **you · added** entry keeps
your original text. Kuru keeps additions in order on resume, fork and retry.
In session exports, `added_inputs.entries` records the text and the request
it preceded. Local turns without additions retain their original format.

The mode can select only parts already due to receive requests. Adding
input preserves the turn's limits. A turn accepts at most 1,024 additions
and 128 KiB of added text, with the same byte limit on rewritten text.
Take back or discard a waiting message before Kuru starts recording it.
Take-back puts it ahead of existing text. A command needs an empty composer.
Queue controls pause during an instruction or permission review.

- `/help`, `/auth`, `/clients`, `/jobs`, `/status`, `/config`, `/copy`, `/theme`, `/parts`, `/cost` and `/quit` run immediately.
  The roster and usage reflect the last settled state.
- Use `/drivers`, `/face`, `/observe`, `/search` and `/shell-profile` while idle.
- While busy, Kuru refuses session commands, `/login`, `/logout`, `/parents`, `/personal` and
  pickers including `/relationships`, `/dreams` and `/undo-dream`. The draft stays editable.
- Shell drafts beginning with `!` stay in the composer for explicit submission.
- Other commands and custom prompts wait alongside messages. A queued
  `/model`, `/mode` or `/effort` with a value affects only the entries after it.

After each result, including a limited answer, Kuru submits the next entry
with its own permission and instruction checks. Cancellation, failure,
switching sessions or opening a session picker puts waiting messages back in order
before the current draft and lists withdrawn commands separately. The queue
is temporary. Quitting reports the unsent count and drops those entries.

## Read the conversation

Long prompts show a preview and a count of hidden lines. Click the count
to read the rest, then click **Collapse** to fold it again. Press
<kbd>Alt</kbd>+<kbd>8</kbd> to toggle the selected prompt or the last
foldable prompt in view. Search reveals hidden matches and copying
includes the full original message.

Click **↓ Latest** or press <kbd>Ctrl</kbd>+<kbd>Page Down</kbd> to jump
back to live output from any earlier page. Your draft stays in place.

Click a turn number, speaker label or token count to see the public prompt,
reply and available activity together. Click a name in the parts sidebar
to see its role and latest public reply, including shared replies. You can
do this while Kuru works. The highlight leaves the addressed recipient
unchanged. Click the same item again or press <kbd>Escape</kbd> to close.

Scrollback fetches bounded pages of the saved public transcript. The window
reports the exact number of public records outside it. Reading an older item
keeps that item and its wrapped row in view while new activity arrives; reaching
the newest edge returns to following the tail. Tool-card details remain temporary
and are not reconstructed from older history. See [Tool cards](./tools#tool-cards)
for preview limits, checked diffs and privacy.

<kbd>Ctrl</kbd>+<kbd>F</kbd> searches saved public messages, including pages outside
the viewport. It is separate from <kbd>Ctrl</kbd>+<kbd>R</kbd> prompt recall and
leaves the unsent draft and paste chips unchanged. The status distinguishes a
match, a scan still in progress, completion and an unavailable or stale scan.
Restart a stale search to read the current revision. Search does not inspect
private peer history or current provisional output.

Click a toolbar setting and choose a row to apply it. Click a file result to
insert its path or a command suggestion to fill the draft without running it.
The composer buttons follow the shortcuts printed on them, including any
custom bindings. While a turn runs, click a queued message to select it,
then **edit** to bring it back or **discard** to remove it.

Read the scope before answering a tool permission or workspace instruction
review. A click takes effect when you press and release on the same enabled
choice. Dragging, resizing or a new request cancels an unfinished click.
The numbered keyboard choices still work.

Mouse capture and focus reporting start enabled and are restored on exit.
When the terminal reports focus loss, a new answer or a review request can
trigger a bell and a “Kuru is ready” notification. Where the previous title
can be restored, Kuru temporarily shows a sanitized session ID.
See [terminal notifications and titles](/reference/configuration#terminal-notifications-and-titles)
for supported terminals and quieter settings.

## Select and copy

Click a public message to mark it with a bar in the left margin. Press
<kbd>Alt</kbd>+<kbd>Y</kbd> or enter `/copy` to send its original text, including
Markdown, indentation and line breaks. With no selection, both actions send
the latest settled public reply. To copy draft text, select it in the
composer first and press <kbd>Alt</kbd>+<kbd>Y</kbd>. The public message
controls exclude tool details, private messages and notices.

To use the keyboard, press <kbd>F11</kbd>, move with <kbd>Up</kbd> or
<kbd>Down</kbd> across messages and saved pages, then press <kbd>Enter</kbd>
to send the selection. Press <kbd>Escape</kbd> to clear it. Your unsent draft
stays in place. Click in the composer to move the caret. Hold <kbd>Shift</kbd>
and click the other end of the text to select it. Some terminals reserve
that gesture for their own text selection.

Kuru sends one OSC 52 request to the terminal, including over a remote shell.
It cannot confirm that the clipboard changed and never reads it. Some terminals
and multiplexers block or limit these requests. Press <kbd>F12</kbd> to release
the mouse and use your terminal’s own text selection. The footer shows when
the mouse is released. Press <kbd>F12</kbd> again to restore Kuru’s controls.

Messages and draft selections over 64 KiB are refused in full. Use `/export PATH` to save the
public session. If a submitted prompt was rewritten before storage, reload
the session and select the saved text.

## Slash commands

| Command                                      | Action                                                                                                              |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `/help [keys]`                               | Show commands, or list active shortcuts by screen                                                                   |
| `/jobs [ID\|stop ID]`                        | [List, read or stop background commands](./tools#background-commands), even while a part is working                 |
| `/keybindings`                               | [Edit personal shortcuts](#accessibility) while idle and restart to apply changes                                   |
| `/auth`                                      | Check local ChatGPT status and [review project sharing](/guide/authentication#review-a-destination)                 |
| `/login [--device\|--no-browser]`            | [Sign in](/guide/authentication#sign-in-inside-the-terminal) without leaving the session                            |
| `/logout`                                    | [Sign out](/guide/authentication#sign-out) across Kuru processes using this data directory                          |
| `/clear`                                     | Clear the visible conversation; keep stored turns and the session                                                   |
| `/new`                                       | Start another session using current shared project memory                                                           |
| `/resume`, `/sessions`                       | Open the [session picker](../concepts/sessions.md). Press ↵ to resume or Ctrl+F to choose a turn and name a fork    |
| `/resume SESSION_ID`                         | Resume one exact active session                                                                                     |
| `/export PATH`                               | Export this public session as Markdown                                                                              |
| `/theme [NAME]`                              | Preview colors or apply a named palette for this run                                                                |
| `/copy`                                      | Send the selected public message or latest settled reply to the terminal clipboard                                  |
| `/clients [allow\|revoke ID]`                | List the session ID, connections and queue. Allow or revoke one connection’s input and cancellation access.         |
| `/status`                                    | Show the session, project, memory directory, selections, turns, and known usage locally                             |
| `/config`                                    | Inspect captured settings and current selections                                                                    |
| `/compact [ID]`                              | Compact retained context for one or all active identities                                                           |
| `/drivers [NUMBER]`                          | Inspect [what shaped a reply](../concepts/frameworks#what-shaped-a-reply)                                           |
| `/face [ID wear\|drop\|identify]`            | Inspect or change a declared face                                                                                   |
| `/observe`                                   | Ask the configured observer about the last reply                                                                    |
| `/parts` or Ctrl+P                           | Inspect roles, activity and last modeled states, including archived parts                                           |
| `/relationships [ID]`                        | Inspect a relationship's members, activity, retained history and notes                                              |
| `/units`                                     | Inspect [unit standing and changes](../concepts/frameworks#when-membership-changes)                                 |
| `/units apply EVENT`                         | Apply a declared event                                                                                              |
| `/units archive ID`, `/units restore ID`     | Change active membership while retaining memory                                                                     |
| `/units undo ID`                             | Reverse the latest eligible change for this identity                                                                |
| `/workers`                                   | Open this session's [private worker transcripts](../concepts/sessions#inspect-private-worker-transcripts)           |
| `/profile [NAME]`                            | List [profiles](./configuration#conversation-profiles) or change the next turn's instructions                       |
| `/exercise [NAME]`                           | List [guided exercises](../concepts/frameworks#profiles-and-guided-exercises) or start one in this session          |
| `/exercise exit`                             | Leave the exercise, including during a turn                                                                         |
| `/procedure [stop]`                          | Show or stop the mode's [internal procedure](../concepts/frameworks#internal-procedures)                            |
| `/condition`                                 | Inspect the [modeled condition](../concepts/frameworks#modeled-conditions), frame and pace                          |
| `/condition signal NAME VALUE CONFIDENCE`    | Supply one declared signal while idle                                                                               |
| `/condition frame NAME`                      | Choose an available frame while idle                                                                                |
| `/condition reset`                           | Clear supplied signals and restore the initial frame in the current scope                                           |
| `/parents [stop\|allow\|approve N]`          | Inspect [parent stores](../concepts/memory#parent-directories), set a private limit or approve a listed destination |
| `/personal [on\|off\|approve\|profile]`      | Choose [personal memory](../concepts/memory#personal-identity), review its recipient or confirm profile entries     |
| `/dream`                                     | Run consolidation and report the published counts                                                                   |
| `/dreams [BRANCH]`                           | Read published dreams or inspect a retained candidate                                                               |
| `/undo-dream`                                | Review and confirm undo of the latest membership, stage or value change                                             |
| `/mode ifs`                                  | Choose a built-in or a [mode file](/reference/authored-modes) by `@ID`                                              |
| `/modes [NAME]`                              | List available and missing modes or inspect one declaration and its defaults                                        |
| `/model [@PART] [MODEL_ID]`                  | Select a model and its advertised default effort                                                                    |
| `/effort [@PART] [LEVEL]`                    | Pick effort or use `default` to clear an explicit value                                                             |
| `/focus NAME_OR_ID`                          | Focus a part or relationship under the mode's rules                                                                 |
| `/focus auto`                                | Return to contextual speaker selection                                                                              |
| `/relate KIND ID,ID`                         | Activate protection, polarization, or alliance among 2–4 members                                                    |
| `/memory NAME_OR_ID`                         | Inspect an identity's stored memory                                                                                 |
| `/notes NAME_OR_ID` or Ctrl+N                | Inspect notes. Select with ↑↓, press e to edit or f to forget, then F2 to confirm                                   |
| `/memory-candidates [CURSOR]`                | List one bounded page of retained dream candidate refs                                                              |
| `/memory-candidate-status BRANCH`            | Recheck one exact retained candidate ref                                                                            |
| `/memory-candidate-abandon BRANCH BASE HEAD` | Explicitly abandon the exact inspected candidate                                                                    |
| `/retry`                                     | Safely retry the last durably retained local submission                                                             |
| `/search [FILTERS] TEXT`                     | [Search project memory](../concepts/memory#search-retained-words) while idle and open a source                      |
| `/cost`                                      | Show session and part usage, price estimates and provider time                                                      |
| `/permissions`                               | Inspect grants and [manage Auto, Explicit, reviewer, guidance and history](./configuration#automatic-review)        |
| `/shell-profile [PROFILE]`                   | Inspect or change the [shell profile](./tools#shell-profiles) for new commands in this session                      |
| `/mcp prompt ALIAS NAME [JSON]`              | [Start a turn with a listed MCP prompt](./mcp#bring-server-text-into-a-conversation)                                |
| `/tools`                                     | Inspect built-in and effective MCP tool aliases and their current status                                            |
| `/memory-status`                             | Inspect the project's memory store and current revision                                                             |
| `/memory-history [HASH]`                     | [Compare revisions and preview note reverts](/concepts/memory#compare-and-revert-notes) or inspect a writer         |
| `/quit`                                      | End a solo session or detach and let other clients continue                                                         |
| `/metrics [json]`                            | Show settled operation counts and durations in this invocation                                                      |

Use <kbd>F1</kbd> or `/theme` to preview the highlighted colors. Type to filter,
press <kbd>Enter</kbd> to apply or <kbd>Escape</kbd> to restore your colors.
`/theme high-contrast-light` applies one choice immediately. The picker
keeps your draft and queue intact. A review prompt closes the preview.
See [terminal presentation](./configuration#terminal-presentation) for the
built-in choices, user files and automatic background matching.

Choose a built-in with <kbd>F4</kbd> or type `/mode` followed by
[`ifs`](../concepts/frameworks#ifs),
[`polyvagal`](../concepts/frameworks#polyvagal),
[`freudian`](../concepts/frameworks#freudian),
[`jungian`](../concepts/frameworks#jungian),
[`transactional`](../concepts/frameworks#transactional) or
[`dialogical`](../concepts/frameworks#dialogical). To inspect the rules before
switching, try `/modes jungian`. Use `/modes` to see which file identities
are available too.

Model, effort, and framework selections made here are [saved for the project](./configuration#remembered-choices). Identity names must be unambiguous; `/parts` provides IDs.

Use **Ctrl+P** to inspect [parts and relationships](../concepts/memory#relationships)
while keeping an idle draft. Tab switches lists, ↑ and ↓ select a row and
PgUp/PgDn scroll its details. Press **t** on either list for the selected
[state timeline](../concepts/memory#state-timelines). Inside a relationship, press **a** for activity,
**h** for history or **n** for notes. Use → for an older page when offered,
← for the relationship list and Esc to close. While a turn is running,
`/parts` shows the active roster immediately. Wait for idle to open a full
relationship view.

Use `/dreams` or press **d** from either list to see [dream history](../concepts/sessions#dreaming).
Use ↑ and ↓ to select, PgUp/PgDn to read, → for another page and Esc to close.
Press **u**, then **F2** to undo the change marked **can undo**. Only
the latest membership, stage or value change is eligible.

Tab switches to the candidate list. Press Enter to inspect one or use
`/dreams BRANCH` directly. On a verified open proposal, **F3** accepts the
whole dream. To discard the whole candidate including its summaries, press
**r**, then **F2**. Esc cancels either confirmation. If a result is
unresolved, **F2** checks the original decision without sending it again.

Plain `/config` shows the launch snapshot without rereading files or activating new workspace authority. It shows bounded per-layer and final-leaf sources, redacts secret-bearing values, and leaves named environment-variable references visible without resolving them. The captured saved mode/model/effort and the current live runtime selection are labeled separately. While idle, use `/config set KEY VALUE [--local|--project]` to [save a choice](./configuration.md#saving-choices-in-a-file) and switch the running session. Keys are `mode`, `model` and `effort`. Use `/config set effort --default` to request the provider default. The local target is the default.

`/compact` reports the actor, covered source range and accepted summary identity; automatic compaction shows the same checkpoint information. These notices contain no private summary or history text, and the original records remain stored. Accepted checkpoints still produce a notice if the surrounding operation is cancelled. A candidate checkpoint notice does not mean the candidate was promoted. Headless `kuru run` writes compaction notices to stderr, preserving stdout's answer or JSON.

Ctrl-C cancels an active headless run and waits for its operation and memory cleanup. Confirmed compaction notices remain on stderr. Plain/final JSON output begins after a completed turn; opt-in stream JSON can already contain public progress. Interrupting output never undoes a completed turn.

Type `/` to see commands, usage and descriptions. Search ignores case and
hyphens. Exact names come first, then prefixes, later words in names and words
in descriptions. During work, each command shows whether it runs now, queues
or is refused. Browsing and filling suggestions use only local information.

Up and Down move the highlight. Tab completes just the command name. Enter
runs the selected command or waits for missing arguments. Description matches
start unselected. To quit, remove or reverse stored work, move onto the command
or type its full name. After a space, Tab or Enter on a value you highlighted
fills just that argument. Without a selection Enter submits your draft as
written. Escape closes the list without editing or cancelling.

`/clear` clears this terminal view. Stored conversation, usage and session identity remain available after resume. `/status` uses the local session snapshot, includes the escaped memory directory, and makes no provider request. Local output such as `/help` stays where it appeared as later turns complete.

Custom prompt commands use `.kuru/commands/NAME.md` in the project or `commands/NAME.md` under Kuru's user configuration directory. A file needs YAML `name` and `description` frontmatter followed by a nonempty Markdown prompt. `/NAME` sends the captured prompt as a normal turn; optional arguments are separately labeled literal text. It never runs a shell command. Built-in names win collisions, followed by project and user entries. After workspace trust, `/help` and Tab show only effective commands. Project entries join the complete base authority manifest; see [skills and custom prompts](./configuration#skills-and-custom-prompts).

## Codex part settings

With [provider assignments](./configuration#assign-a-provider-to-a-part), `/model @` shows each part's provider and source. Edit `part_models` to change an assignment. The picker and per-part commands save Codex choices only. Use `/cost` for the services that handled earlier calls.

Type `/model @` or `/effort @` to see each part's effective pair and source. In Freudian mode, open the picker for one part with `/model @Reality`. Follow with `/effort @Reality`. You can also supply the model ID or effort directly after the name. Use `@"New Planner"` around names with spaces, or the stable ID from `/parts`. Leave off `@PART` for the project setting.

Choose **Clear saved choice** or type `/model @Reality clear` or `/effort @Reality clear` to remove the saved pair. `clear` requires a part. Use `/effort default` for the project or `/effort @Reality default` for just that part to clear the explicit effort. Prefix a literal model ID such as `clear` or `@example` with `=`, as in `/model =clear`. An overriding file can still determine the [effective choice](./configuration#codex-choices-by-part).

Kuru accepts a new effort unless the selected model advertises a nonempty list without it. Contradictions at startup trigger a notice. A provider refusal identifies the part and choice. Kuru keeps the requested pair and lets other parts continue when possible.

## Session and part costs

On wide terminals, Activity shows how a turn starts. **All** asks the pool unless you target one part. **Shortlist** asks up to a declared limit. **Facing only** starts directly with a speaker. [IFS](../concepts/frameworks#ifs) starts with up to three peers or goes directly to an addressed part. Skipped parts keep their messages, private memory and identities. Activity marks any later join without showing the private draft.

For [Messages](/guide/authentication#use-anthropic-messages), `/cost` includes
both cache reads and cache writes in input. A separate line shows reported
writes. An unavailable cache-write rate makes the price incomplete.

`/cost` lists the optional [draft tier](./configuration#codex-deliberation-tier) separately from current part choices. It applies only to project choices during deliberation. A change in model or effort also changes the cache key. Compare cached input and the total estimate together.

`/cost` shows session totals first. Page down for each part and relationship, including archived IDs. The model and effort shown are current. Token counts and estimates come from actual invocation records, including reported usage from compaction and interrupted work. Subscription prices are comparisons to API pricing. They do not indicate a bill or quota.

Each part's timing shows the configured provider. If the part used several providers or a request was rejected or left unconfirmed, the rows separate answered calls, attempts and rejections by provider. Each send through a [key pool](./configuration#ordered-api-keys) counts as an attempt. An incomplete count means the historical record lacks some attempt details.

For configured providers, rates advertised by the server and
[model assumptions](./configuration#model-assumptions) have separate
subtotals. Each invocation keeps its original rates even after a settings
change. The status row marks assumed or server rates and points to `/cost`
when the totals use more than one source.

Provider time adds each send attempt, including retries, and excludes queueing, request preparation and retry delays. Calls can run concurrently. Earlier records without timing and missing reports or prices remain unknown or incomplete.

## CLI commands

| Command                                                        | Purpose                                                                                                                                                                                                                                                                                                                 |
| -------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kuru run ["PROMPT"]`                                          | Run one turn without the TUI; accept piped UTF-8 input and add `--json` for final structured output                                                                                                                                                                                                                     |
| `kuru run "PROMPT" --turn-id ID`                               | Use a bounded explicit turn ID for exact retry in the resumed session                                                                                                                                                                                                                                                   |
| `kuru profiles`                                                | Show the [local user](../concepts/data-privacy#local-user-profiles) and directories for this launch                                                                                                                                                                                                                     |
| `kuru profiles use NAME`                                       | Remember a local user for future launches. Use `default` to return to the original data and settings.                                                                                                                                                                                                                   |
| `kuru login`                                                   | Start browser sign-in for ChatGPT subscription access                                                                                                                                                                                                                                                                   |
| `kuru login --no-browser`                                      | Print the browser sign-in URL for you to open                                                                                                                                                                                                                                                                           |
| `kuru login --device`                                          | Use device authorization                                                                                                                                                                                                                                                                                                |
| `kuru auth`                                                    | Print redacted local authentication status as JSON                                                                                                                                                                                                                                                                      |
| `kuru doctor [--online] [--json]`                              | Inspect local configuration, routes, trust, memory and embedded engine. Optionally check catalog access and updates                                                                                                                                                                                                     |
| `kuru completions SHELL [--external-usage]`                    | Print a script for `bash`, `zsh`, `fish` or `powershell`. The optional flag uses a separately installed Usage executable.                                                                                                                                                                                               |
| `kuru man`                                                     | Print the installed command manual as roff.                                                                                                                                                                                                                                                                             |
| `kuru canary --model MODEL_ID`                                 | Optionally check the fixed ChatGPT route with one bounded no-tool request                                                                                                                                                                                                                                               |
| `kuru logout`                                                  | [Sign out locally and report ChatGPT grant revocation separately](/guide/authentication#sign-out)                                                                                                                                                                                                                       |
| `kuru models`                                                  | Discover provider models and advertised efforts                                                                                                                                                                                                                                                                         |
| `kuru package <COMMAND>`                                       | [Review and manage packages](/reference/packages). Use `kuru package install SOURCE [--select NAME]` for a directory, tar.gz file, public HTTPS archive or pinned GitHub repository                                                                                                                                     |
| `kuru modes [NAME]`                                            | List reviewed definitions and diagnostics or inspect one mode, such as `@workshop`                                                                                                                                                                                                                                      |
| `kuru config`                                                  | Print captured base configuration with secret values redacted and saved preferences omitted                                                                                                                                                                                                                             |
| `kuru config set KEY VALUE`                                    | Save a [mode, model or effort](./configuration.md#saving-choices-in-a-file) locally or with `--project`. Use `effort --default` to request the provider default.                                                                                                                                                        |
| `kuru trust status`                                            | Inspect exact-workspace authority and complete-manifest approval without creating state                                                                                                                                                                                                                                 |
| `kuru trust approve [--yes]`                                   | Review and persist approval for the complete current authority manifest                                                                                                                                                                                                                                                 |
| `kuru trust revoke`                                            | Remove the exact workspace's approval without confirmation                                                                                                                                                                                                                                                              |
| `kuru sessions`                                                | List saved sessions                                                                                                                                                                                                                                                                                                     |
| `kuru sessions rename ID LABEL`                                | Change one session's label                                                                                                                                                                                                                                                                                              |
| `kuru sessions remove ID`                                      | Reversibly remove a session from ordinary listing and resume                                                                                                                                                                                                                                                            |
| `kuru sessions restore ID`                                     | Restore one removed session with its identity and transcript                                                                                                                                                                                                                                                            |
| `kuru sessions fork ID SETTLED_NODE_ID [--label NAME]`         | Fork the public prefix and share current project memory. Without a name, the label identifies the source                                                                                                                                                                                                                |
| `kuru sessions export ID --format jsonl --output PATH`         | Export one public transcript as chronological JSONL; Markdown is also supported                                                                                                                                                                                                                                         |
| `kuru sessions share ID --output PATH`                         | Preview a [printable selection](../concepts/sessions#share-a-selection-with-a-person) and get the command to save it as a new HTML file                                                                                                                                                                                 |
| `kuru sessions workers ID`                                     | List worker identities and outcomes as JSON Lines, including for a removed session                                                                                                                                                                                                                                      |
| `kuru sessions worker-export ID WORKER_ID --output PATH`       | Save one [private worker transcript](../concepts/sessions#inspect-private-worker-transcripts) to a new JSON file                                                                                                                                                                                                        |
| `kuru memory inventory`                                        | List bounded legacy SQLite project scopes and import status without opening Dolt                                                                                                                                                                                                                                        |
| `kuru memory import [--source-scope SCOPE]`                    | Explicitly import the exact project scope, or a selected inventoried scope for a moved project                                                                                                                                                                                                                          |
| `kuru memory import --all-projects`                            | [Import all eligible legacy projects](../concepts/memory.md#migration-and-backups) under their original identities                                                                                                                                                                                                      |
| `kuru memory status`                                           | Inspect the project store, branch and revision                                                                                                                                                                                                                                                                          |
| `kuru memory parents [stop\|allow]`                            | Inspect parent stores or stop or allow discovery above the current project                                                                                                                                                                                                                                              |
| `kuru memory --personal profile list`                          | [Inspect, add, correct or forget personal profile entries](../concepts/memory#personal-profile) without a provider                                                                                                                                                                                                      |
| `kuru memory history`                                          | List committed memory updates; use `--limit` to select 1–1000 entries                                                                                                                                                                                                                                                   |
| `kuru memory diff FROM TO`                                     | [Compare project revisions](/concepts/memory#compare-and-revert-notes), optionally with `--owner ID`                                                                                                                                                                                                                    |
| `kuru memory blame ID --note N`                                | Trace a note's origin, or use `--summary SUMMARY_ID` to trace a compaction                                                                                                                                                                                                                                              |
| `kuru memory revert ID --to HASH`                              | [Preview a selective note revert](/concepts/memory#compare-and-revert-notes) before applying the reviewed choices                                                                                                                                                                                                       |
| `kuru memory candidates`                                       | List retained dream candidate refs; use `--limit` and the opaque `--after` cursor                                                                                                                                                                                                                                       |
| `kuru memory candidate-status BRANCH`                          | Recheck one exact retained candidate ref                                                                                                                                                                                                                                                                                |
| `kuru memory candidate-abandon BRANCH --base BASE --head HEAD` | Explicitly abandon the exact inspected candidate                                                                                                                                                                                                                                                                        |
| `kuru memory notes ID`                                         | Read notes, episodes and digests for one identity. Use `--limit` from 1–1000 (default 100) and `--cursor TOKEN` for earlier pages                                                                                                                                                                                       |
| `kuru memory search TEXT`                                      | [Search retained words](../concepts/memory#search-retained-words), filter by owner, session or kind, or open a hit with `--open SOURCE`. Use `kuru memory --personal search TEXT` for a separate personal search                                                                                                        |
| `kuru memory timeline ID [--limit N] [--cursor NEXT]`          | Read state reports from newest to oldest in pages of 1–1024 (default 50)                                                                                                                                                                                                                                                |
| `kuru memory edit ID --note SEQUENCE --text TEXT`              | Replace the wording of one active note, preserving its sequence and earlier revisions                                                                                                                                                                                                                                   |
| `kuru memory edits ID --note SEQUENCE`                         | Show earlier wording, editor and revision, newest first. Use `--limit` from 1 through 100 (default 20)                                                                                                                                                                                                                  |
| `kuru memory forget ID --note SEQUENCE`                        | Remove one selected current note and retain prior revision history                                                                                                                                                                                                                                                      |
| `kuru memory forget ID --report SEQUENCE`                      | Remove one state report and keep the earlier revisions                                                                                                                                                                                                                                                                  |
| `kuru memory purge --yes`                                      | Remove one project's managed current memory and Dolt history after explicit confirmation                                                                                                                                                                                                                                |
| `kuru memory export`                                           | Export every application record from one committed active-memory snapshot                                                                                                                                                                                                                                               |
| `kuru memory seal --yes`                                       | [Seal an existing project](../concepts/memory#seal-project-memory). Confirm separately that you saved the directory recovery key on first use                                                                                                                                                                           |
| `kuru --recover-memory memory verify PATH`                     | Prompt privately for the source directory key when the keychain is unavailable                                                                                                                                                                                                                                          |
| `kuru memory backup PATH`                                      | Publish a new private native image, including retained history, refs, working sets and usage                                                                                                                                                                                                                            |
| `kuru memory verify PATH`                                      | Independently restore and validate a selected immutable backup                                                                                                                                                                                                                                                          |
| `kuru memory restore PATH [--remap-project]`                   | Restore into an absent memory target; explicitly select remapping for a different canonical project                                                                                                                                                                                                                     |
| `kuru dream`                                                   | Run explicit consolidation                                                                                                                                                                                                                                                                                              |
| `kuru cancel-dream ID`                                         | Cancel one finishing exit dream using the ID in its closing notice and wait for cleanup                                                                                                                                                                                                                                 |
| `kuru undo-dream`                                              | Restore prior membership, stages and learned values                                                                                                                                                                                                                                                                     |
| `kuru tools`                                                   | Inspect filtered tools and disabled/live/stale/degraded MCP aliases                                                                                                                                                                                                                                                     |
| `kuru mcp serve`                                               | [Serve pool inspection, turns and outside mail](./mcp#serve-a-pool-over-stdio) to an MCP client over stdio                                                                                                                                                                                                              |
| `kuru mcp login ALIAS`                                         | Sign in to one OAuth-enabled MCP alias with a loopback browser callback                                                                                                                                                                                                                                                 |
| `kuru mcp login ALIAS --no-browser`                            | Print browser and same-host/forwarded-callback guidance                                                                                                                                                                                                                                                                 |
| `kuru mcp login ALIAS --device`                                | Use an advertised device authorization flow                                                                                                                                                                                                                                                                             |
| `kuru mcp status ALIAS`                                        | Inspect redacted local MCP authorization and availability state                                                                                                                                                                                                                                                         |
| `kuru mcp logout ALIAS`                                        | Delete the local MCP credential and report remote revocation separately                                                                                                                                                                                                                                                 |
| `kuru tool NAME --args '{}'`                                   | Invoke a tool with JSON arguments                                                                                                                                                                                                                                                                                       |
| `kuru serve`                                                   | Start authenticated loopback [A2A ingress](./a2a)                                                                                                                                                                                                                                                                       |
| `kuru update`                                                  | [Install an explicit release or source checkout; Unix refuses manager-owned files](/guide/installation#update-deliberately)                                                                                                                                                                                             |
| `kuru control host`                                            | Accept JSON-RPC 2.0 over stdio. The original client can manage saved sessions while idle. Start with `control.hello` and `{"version":1}`. To review questions, choose `--review-tools once` or `--review-tools grants` and independently `--review-instructions`. Include the display limit in `review_bytes` at hello. |
| `kuru control attach SESSION_ID`                               | Watch a running terminal or control host from the same project and data directory. Use `/clients` in the terminal or `client.drive` on the host to grant input and cancellation to a specific connection.                                                                                                               |

Supply `--resume SESSION_ID` with `dream` or `undo-dream` when targeting a saved conversation.

Use `kuru sessions` to find an ID. A fork also needs a settled node from the
session's fork boundaries. Add `--label LABEL` for the new title and optionally
`--child-id ID` for a new unique ID. Session export takes `--format markdown`
(the default) or `--format jsonl`. Memory export takes `--format json` (the
default) or `--format markdown` and includes private records. Both write to
stdout unless you supply `--output PATH`.

When you reopen a session, a label such as **via telegram · group:-10342** marks
a message received through a channel. Copying the message keeps the text
alone. Forks and both export formats retain the label's two fields in
`record.channel_source` as `channel` and `conversation`. Local messages omit
this field. Check the conversation ID before sharing an export. It can
identify the sender in a private chat.

A `check-in via` label marks a scheduled turn. The message is the purpose
you supplied when you opted in. Both export formats include
`record.channel_source.scheduled` set to `true` only for these turns.
A printable selection identifies the scheduled channel and omits the
conversation ID.

New requests and shell entries include `admitted_at_unix_ms`, the local
memory service's admission time in UTC milliseconds since the Unix epoch.
Retries and forks keep the original request time. Older entries without a
recorded time stay undated.

After a [first conversation](/guide/first-conversation), inspect your sessions and project tools.

```sh
kuru sessions
kuru sessions export SESSION --format jsonl
kuru sessions fork SESSION NODE --label Review
kuru memory history --limit 5
kuru tools
kuru tool file_list --args '{"path":"."}'
```

Replace `SESSION` and `NODE` with the IDs you chose. Pass tool arguments as
one JSON object. The shell defaults to unrestricted process authority. Use
`kuru file list [--limit N]` to find file checkpoint IDs, `kuru file inspect ID`
to check a receipt and `kuru file undo ID` to reverse a matching edit.
`kuru file prune ID` removes the checkpoint. Adding `--discard-uncertain`
discards unresolved evidence without undoing the effect.

`kuru serve --bind 127.0.0.1:7437 --token-env KURU_A2A_TOKEN` shows the
default loopback address and the **name** of the variable holding the bearer
token. Behind an authenticated HTTPS gateway, use `--advertise-url URL`
to set the public address on the [agent cards](./a2a#start-local-ingress).
For a native update, pass `--version VERSION --release-base LOCATION`
with a release URL or local directory. To build from a trusted source checkout,
use `--source PATH` on its own. See [installation](/guide/installation).

Authentication commands use Kuru's private store, without a Codex CLI or another
application's tokens. `auth` does not create credentials or open project memory;
it is not a live access check. `logout` leaves environment-supplied API keys
unchanged. For API-key access, set `OPENAI_API_KEY` and select
`--provider responses --model MODEL_ID`. See [authentication](/guide/authentication).

`kuru doctor` reports fixed human or JSON observations without contacting a
provider, refreshing credentials, starting memory, provisioning Dolt, or
repairing data. After any required workspace review, it checks the selected
API key variable for nonblank Unicode text suitable for a request header.
Only the provider can confirm access. A cold memory store can remain unverified
because the doctor only queries an already-published owner through a bounded
read-only connection. See [Troubleshooting](/guide/troubleshooting) for states
and exit codes.

`kuru doctor --online` adds [two checks](/guide/troubleshooting#online-checks).
It requests the selected provider's model catalog once when authorized and
reads the latest release manifest independently. It never sends a prompt,
rotates credentials, writes a notice cache or installs an update. The JSON
report adds `provider_catalog` and `release` to `checks` under schema 1.

Commands that encounter a newer project or usage schema stop with
`newer_memory_schema`. Keep the store as it is and open it with a newer Kuru.
For a running memory service with a newer project schema, `kuru doctor --json`
reports that condition on the memory check, the action `upgrade_kuru` and
`versions` with `schema`, `found` and `supported`. Doctor exits with code 3.

## Dictate a draft or hear an answer

Voice starts off each time you open the terminal. Type `/voice` to see
your choices. The full screen shows the selected speech sources at the
top. Plain mode prints each change on its own line.

1. Choose `/voice local` for English dictation with the included Whisper
   model. Or choose `/voice chatgpt` to send the recording through your
   active ChatGPT sign-in for transcription. Use `/login` first for that route.
2. With the composer idle, press **Alt+V** once. Check that **Recording**
   and the intended source are visible. Press **Alt+V** again to finish.
   **Esc** discards the recording. If your terminal intercepts Alt+V,
   change `composer.dictate` in [your shortcuts](#change-keyboard-shortcuts).
3. Review the draft, edit it and press **Enter** yourself. Check any
   leading `/` or `!` as carefully as you would with typed commands.
   An approval, review or question still needs your own input.

At 8 MiB of mono samples (about 4 minutes 22 seconds), Kuru ends capture
and transcribes the clip. You can pause, move the pointer or scroll while
dictating. Typing, leaving the composer or losing focus during recording
or transcription cancels dictation. Device failure or an account
change leaves the existing draft available. No failure switches speech
sources or sends the recording through an API key.

Use `/voice read on` for spoken public replies. Kuru reads each new answer
after it settles, starting with the speaker's displayed name. Playback uses
local Flite voices. For example, `/voice assign Alex kal` chooses Kal for
a speaker called Alex. Use `slt` to return that speaker to the default.
If a new answer arrives while the terminal lacks focus or a review or
question is open, up to eight replies wait to play in order.

While **Playing** appears, **Esc** stops speech first. Press it again to
cancel the running turn or dismiss a review. Starting a recording, losing
focus, opening an external editor or using `/voice stop` also stops speech.
Interrupted playback stays stopped and the text stays in the transcript.
`/voice read off` turns off reading. `/voice off` stops both features and
clears assignments.

Kuru discards audio after processing or cancellation. With local speech,
recordings and playback text stay on this machine for speech processing.
ChatGPT dictation uploads your clip after capture ends. Cancelling cannot
recall bytes already sent. Once you submit the text, your normal provider,
hooks, approvals, permissions, history and export rules apply.

### Device access

- **macOS** uses Core Audio. Allow the requesting terminal or app in
  [Microphone settings](https://support.apple.com/guide/mac-help/control-access-to-the-microphone-on-mac-mchla1b1e1fe/mac).
- **Windows** uses the default WASAPI device. Enable microphone access
  for desktop apps in [Windows privacy settings](https://support.microsoft.com/en-us/windows/turn-on-app-permissions-for-your-microphone-in-windows-94991183-f69d-b4cf-4679-c98ca45f577a).
- **Linux** tries PulseAudio and then ALSA. Check that the current user
  has a working default capture and playback device in the host session.

If a device is unavailable or permission is refused, check the default
device and operating system settings, or keep typing. A terminal over SSH
uses the machine running Kuru. The control connection carries no audio.

## Check offline speech

Run `kuru voice check` to test the bundled English speech engines. Flite
speaks a fixed phrase in memory, Whisper tiny.en transcribes it and a
second voice speaks a reply. The check never opens a microphone or speaker,
activates your workspace, or contacts a provider. Read the bundled notices
with `kuru voice licenses`. If the check fails, you can keep typing while
you repair or reinstall Kuru.

## Messaging accounts

Use `kuru gateway list` on the machine where Kuru runs. You can inspect
pending invitations, senders, permissions, enabled groups and session IDs
without reading a token. Local setup does not start a receiver. If the
access record is busy, retry the list. If delivery checks are unavailable,
Kuru still lists access and blocks dispatch until the history is usable.

| Command                                                 | Effect                                                            |
| ------------------------------------------------------- | ----------------------------------------------------------------- |
| `kuru gateway run`                                      | Connect saved Telegram, Discord and Slack bots.                   |
| `kuru gateway run --token-stdin telegram`               | Read a token from a pipe for this run only.                       |
| `kuru gateway run --token-stdin discord`                | Run only Discord with a token from a pipe.                        |
| `kuru gateway run --token-stdin slack`                  | Run only Slack with two tokens from a pipe.                       |
| `kuru gateway status`                                   | Check each adapter locally, even during an outage.                |
| `kuru gateway add telegram`                             | Store or rotate a Telegram bot token.                             |
| `kuru gateway add discord`                              | Store or rotate a Discord bot token.                              |
| `kuru gateway add slack`                                | Store or rotate the Slack bot and app token together.             |
| `kuru gateway remove PLATFORM`                          | Remove that credential. Pairings remain.                          |
| `kuru -C PROJECT gateway pair CODE`                     | Pair the account with this exact checkout.                        |
| `kuru gateway revoke PAIRING`                           | Revoke the account and all of its bindings.                       |
| `kuru gateway group enable PLATFORM INSTALLATION ROOM`  | Admit addressed messages from paired members of one group.        |
| `kuru gateway group disable PLATFORM INSTALLATION ROOM` | Block that group and retire its bindings.                         |
| `kuru -C PROJECT gateway bind BINDING SESSION`          | Review an existing session’s audience locally before redirecting. |

Pipe the token from a secret manager into `add`, one line for the bot
and a second line for Slack’s app token. A terminal prompt would echo
the secret, so `add` refuses terminal input. Keep tokens out of shell
arguments, project files and chat. The private data directory selects
one credential per platform in the operating system’s credential service.
Use the same `--data-dir` for all commands. If native storage is unavailable,
Kuru stops credential setup. Stop the receiver before rotating or removing
its credentials.

Check the platform installation and numeric or opaque account ID before
pairing. A code lasts 15 minutes and works once. Use `--own` only for an
account you control. Its turns may use your applicable tool grants. Leave
this flag off for a guest. Use `--approve` independently to let a direct
conversation answer a named tool request once or deny it. For this option,
start pairing in that account’s direct chat. If a group invitation is
already pending, let that code expire before asking again. Only one
approver can serve the project and installation. A guest never inherits
your saved grants.

Choose the project carefully. Paired senders can trigger tools that the
project permits, including shell commands if allowed. A reply may reflect
project files and shared project memory. Use a separate project for a
conversation that needs a different boundary.

A group starts disabled. Each member needs a pairing, and each pairing
has a separate session in each conversation. The platform operator sees
messages and attachments. Group members can see replies, including facts
a reply draws from an earlier conversation after a redirect. Review that
audience before confirming. Revoking access does not erase memory or copies
the platform already holds.

### Chat from Telegram

1. Create a bot with [BotFather](https://core.telegram.org/bots/tutorial#obtain-your-bot-token), keep the token private and stop any existing polling or webhook for that bot. Store the token with `kuru gateway add telegram` or pipe it to `kuru gateway run --token-stdin telegram`.
2. Run `kuru gateway run` if you stored the token. Send your bot a direct message. Compare its pairing code and your account ID with `kuru gateway list` in another terminal.
3. Pair locally with `kuru -C PROJECT gateway pair CODE --own`. Add `--approve` only if you want to answer tool requests there. Send a new message after that second. In a locally enabled group, start a message with `/ask@YourBotName` or `@YourBotName`.
4. Send `kuru status` in chat to repeat the retention and audience notice. Use `kuru gateway list` locally to find the session ID, then `kuru -C PROJECT --resume ID` to see the conversation and its source.
5. Press Ctrl+C where the gateway runs to stop it. Check `kuru gateway status` after an interruption. If a reply is uncertain, inspect the session before sending a new message that could repeat an effect.

### Chat from Discord

1. Create a [Discord bot](https://docs.discord.com/developers/quick-start/getting-started), install it in the intended server and give it permission to view the channel and send messages there. For a thread, allow sending in threads. Kuru receives direct messages and messages that mention the bot without the privileged [message content intent](https://docs.discord.com/developers/events/gateway#message-content-intent).
2. Pipe its bot token into `kuru gateway add discord` and start `kuru gateway run`. To use a single temporary credential, pipe the token into `kuru gateway run --token-stdin discord`.
3. Send the bot a direct message. Verify the code, bot ID and sender ID with `kuru gateway list`. Run `kuru -C PROJECT gateway pair CODE --own`. Include `--approve` only if you want tool questions in that private conversation. Wait a second and send a fresh message.
4. To use a shared conversation, run `kuru gateway group enable discord BOT_USER_ID CHANNEL_ID`. A thread has its own channel ID. Start the message with a mention of the bot. Anyone who can view that channel can see the reply.

### Chat from Slack

1. Set up a [Slack app with Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode/) and an app token with `connections:write`. Subscribe to [`message.im`](https://docs.slack.dev/reference/events/message.im/) for direct messages and [`app_mention`](https://docs.slack.dev/reference/events/app_mention/) for channels. Enable messages to the app in its Messages tab.
2. Give the bot `chat:write` and `im:history`, plus `app_mentions:read` for channels. For private attachments, also grant `files:read`. Install or reinstall the app in the intended workspace.
3. Pipe two lines from your secret manager to `kuru gateway add slack`, the bot token (`xoxb-…`) first and app token (`xapp-…`) second. Run `kuru gateway run`. To use the pair only for this run, pipe both lines to `kuru gateway run --token-stdin slack` instead.
4. Send a direct message. Check the installation and sender ID with `kuru gateway list`. Pair with `kuru -C PROJECT gateway pair CODE --own`. Add `--approve` only if you want to receive tool questions in that direct conversation. Wait a second before sending a new message.
5. To use a shared channel, invite the app and run `kuru gateway group enable slack TEAM_ID.BOT_USER_ID CHANNEL_ID` with the installation shown in the list. Mention the bot first. Kuru replies in the same thread if you wrote in one. Other members of the channel can see the reply.

Use one receiver for this Slack app. Socket Mode can deliver an event to
any connected client. After an interruption, check the local session
before resending a request. Messages sent while disconnected can be missed.

### Connection status and permissions

`kuru gateway status` reports each platform separately. If a token is
rejected the other bots can continue. Press Ctrl+C in the receiver before
replacing a token. Check the session before resending an uncertain turn.
Discord can resume a live session after a brief outage. If that session
expires, check for messages missed during reconnection.

Each [local user](../concepts/data-privacy#local-user-profiles) has its own
credentials, pairings and receiver. Add `--profile NAME` to a gateway
command to work with another one.

The bot treats conversation text literally. With a signed-in ChatGPT
subscription and a model that accepts images, send one supported still
image up to 20 MiB. Without a caption, Kuru asks for a description. If
either side exceeds 2048 pixels, Kuru scales the image proportionally and
shows the original and reduced sizes below the answer.
The API-key and demo routes ask for text. Authorize the project's exact
workspace in Kuru before using any configured capabilities. An unavailable
workspace or changed session stops delivery.

Leave the bound session open in your terminal or `kuru control host` to
use it from the bot. Incoming messages show their source and preserve any
unfinished draft. If the session is busy, check the transcript before
resending. Pair only your own account with `--own`. It can use applicable
temporary grants in that session. Guests cannot use those grants.

Tool questions go privately to the designated approver. Use `kuru allow ID`
or `kuru deny ID` with the complete request ID shown there. The answer
covers one invocation. Session grants, saved grants and instruction review
stay local. While a decision is pending, other senders may need to resend
later. Replies include the public answer and any permission outcome.
The platform operator can see messages, attachments and replies, including
the question preview when you enable remote approvals.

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
Use `--before NUMBER` to read earlier records. Blocked and suppressed
attempts made no send. An uncertain outcome may already have reached
the conversation and consumes the allowance. Kuru keeps the receipt
without retrying that delivery.

### Voice messages

Start `kuru gateway run --voice input` to accept English voice messages.
Once paired, send a short recording up to 8 MiB. Kuru transcribes it
locally and submits the words immediately. Check the transcript in the
session. For sensitive requests, type the message so you can review it
before sending. Use the keyboard or mouse to answer approvals. A recording and its caption
cannot answer a tool question.

Use `--voice both` to also receive a spoken copy of each new, complete
public answer, including answers to typed messages. The text arrives
first. Listen for the speaker number at the start of the recording. An
answer can still arrive as text alone if it is too long or audio fails.

Both settings use bundled speech models. The platform receives the
recordings and can keep copies. Kuru discards audio after processing.
The transcript follows the usual model, hook, history and export rules.
Send `kuru status` to review the current setting. Stop the receiver and
restart without `--voice` for text replies and no voice input.

## Headless input and output

`kuru run` executes one turn. It does not start a batch loop or a control server.
With terminal stdin, supply a prompt argument; Kuru does not wait for terminal
input. With redirected stdin, it reads UTF-8 up to the 128 KiB aggregate prompt
limit before activating configuration, tools, providers or memory. Pipe-only
input is the prompt. An empty pipe preserves the argument exactly. With both
sources, Kuru joins them with `\n\nPiped input (literal data):\n`. The label
counts toward the limit. At least one source must contain nonblank text.
Bare `kuru` still requires a terminal and does not turn piped input into a
headless request.

<!-- @include: ../guide/everyday-use.md#launch-options -->

<!-- @include: ../guide/everyday-use.md#script-review -->

These examples send live requests. To include piped input, use a shell with `printf`.

<!-- kuru-provider -->

```sh
printf 'literal source text' | kuru run 'Summarize this source' --json
printf 'Explain this text' | kuru run --output-format stream-json
```

To require a JSON answer, pass a local JSON Schema file to `--output-schema`.

<!-- kuru-provider-follow -->

```sh
printf '%s\n' '{"type":"integer","minimum":0}' > count.json
kuru run 'How many days are in a week?' --output-schema count.json
```

Kuru reads a regular file of up to 64 KiB relative to the launch directory
and compiles it before opening configuration or memory. Use local references
such as `#/$defs/item`. Kuru rejects external references, nesting over 32
levels and patterns outside the bounded Rust regex engine. The answering
provider receives the schema, so keep secrets out of it. Responses requests
a strict JSON result for supported schemas. Messages and Chat Completions
also request native formatting when the selected model advertises structured
outputs and the schema fits the connector's supported subset. Other requests
use a JSON instruction. Strict tool support alone does not enable answer
formatting.

Kuru checks the entire answer locally before stream redaction or truncation.
The same speaker can correct an invalid answer twice within the remaining
speaking rounds, with tools disabled during correction. If the mode hides
private history, corrections still include that speaker's current request,
tool results and rejected answer within the context budget. Only the final
answer settles. A mode's display label or second voice is omitted from checked text.
Plain output writes only a matching answer. Final JSON adds `validation`
to the usual turn object. The terminal stream record adds `detail.validation`.
The values are `matched`, `mismatch`, `invalid_json` and `missing`. A saved
turn can have a failed check. Treat only exit 0 as successful delivery.

For an exact retry use the same schema content, even if the filename or
whitespace changes. Adding, removing or changing a schema for that turn ID
is an input error. Kuru checks a completed answer again locally without a
provider request or another tool action. In the terminal, `/retry` can display
the stored answer. It cannot finish an interrupted checked turn from the
schema fingerprint alone. If no work was dispatched, resume that session
with `kuru run` and the original prompt, `--turn-id` and `--output-schema`.

On success, `--json` returns the final `TurnOutput` object. Its events include
each tool's settled outcome. A `visibility` event identifies the affected
actor and records the withheld source kind and rule in its JSON detail.
It omits the withheld content. If a batch fails or is interrupted before an
answer is committed, Kuru attempts to write a report with `status`,
`settlement` and a `tools` array. Entries contain `actor`, `call_id`, `name`
and `outcome`. Identified MCP calls also carry `mcp.alias` and
`mcp.original_name` in those entries, tool event details and stream statuses.
Outcomes are `ok`, `error`, `denied`, `cancelled`,
`not_started` or `unknown`. Check the exit code before reading the answer.
An unknown effect needs inspection before another attempt.

`--output-format stream-json` and `--json` are mutually exclusive.
The streaming option writes JSONL envelopes with `version: 1`,
increasing `seq`, `kind`, a safe `turn` correlation and an allowlisted `detail`.

| Kind       | Public content                                                                                         |
| ---------- | ------------------------------------------------------------------------------------------------------ |
| `started`  | Session identity for this one request                                                                  |
| `status`   | Turn phase, actor recovery or tool status, without tool arguments or results                           |
| `snapshot` | Facing text, request round, snapshot sequence and truncation; a replaceable snapshot, not a text delta |
| `gap`      | Exact broadcast omissions, observed coalescing and separately unknown watch loss                       |
| `terminal` | Outcome/settlement and completed answer metadata, truncation and exact-retry reuse when available      |

Without an output schema, a declared public voice or face adds its label to the answer.
The completed stream record also carries it in `detail.presentation`.
It is absent for ordinary replies. The separate `expression` events in
`--json` include the recorded influences and face settings. Those details
stay out of streaming status and terminal metadata.

A `selecting` status carries `detail.selection`. A completed terminal record
repeats the last selection, even if statuses were coalesced or the result
was reused. The object contains a public `speaker` UUID, `dynamic`, `rule`
and, when applicable, a `fallback` cause of `unavailable` or
`required-draft-failed`. Private keys map to stable UUIDs. Labels are at
most 48 ASCII bytes. Old turns without this evidence return `null`.
Reasons, activation scores and notes stay out of the stream.

An `arrangement` status carries a typed `detail.notice`. Its `rule` is
`tier`, `blocked`, `strength`, `coupled` or `contact`. Indices start at
zero in the declaration. The notice contains no message, report text or
personal assessment. The completed `--json` event list preserves these
decisions even if intermediate statuses were coalesced.

A `unit-degree` status carries the public `actor` UUID, `kind` and `level`
from 0 to 1. The `external` kind identifies a centre outside its set. The
full JSON turn trace includes each modeled effect and target. The public
stream omits targets and may combine status updates.

Worker crashes, stalls, replacements and exhausted counts appear on stderr.
A live `actor-lifecycle` status includes the actor ID, action, reason,
replacements used and limit. Completed `--json` results retain these events
in the turn trace. See [worker recovery and limits](configuration.md#budgets-and-dreaming).

Records are bounded to 256 KiB; stream answer text is bounded to 32 KiB and
reports truncation. Private summaries, peer messages, tool bodies and raw errors
are excluded. These stream caps do not truncate successful `--json` output,
which keeps the complete TurnOutput object and existing turn/provider limits. A signal
during foreground shutdown or delivery cancels a pending exit dream and
awaits cleanup. A completed turn stays saved. Once the command returns,
use the exact `kuru cancel-dream ID` command printed on stderr. Run it as
the same local user from any directory. The ID expires with the dream.
Debug information, hook reports, confirmed compaction notices and
errors remain on stderr. Progress gaps do not report an exact number of lost
tokens. Ctrl+C and a targeted Windows Ctrl+Break both request controlled
cancellation. A writable stream receives at most one terminal record after
cleanup. Closed output or interruption during a blocked write can leave partial
records or no terminal. Cancellation delivery is best effort and never delays
owned cleanup.

| Exit  | Meaning                                                                                |
| ----- | -------------------------------------------------------------------------------------- |
| `0`   | Completed turn and acknowledged final output; nonfatal denied tools can still complete |
| `2`   | Invalid input/CLI or exact turn ID reused with different input                         |
| `3`   | Overall permission, workspace trust or provider destination refusal                    |
| `4`   | Settled answer failed schema validation, was invalid JSON or was missing               |
| `130` | Controlled cancellation or interruption of held output                                 |
| `141` | Broken stdout after awaited owned cleanup                                              |
| `1`   | Other failure, uncertainty or cleanup failure                                          |

Cancellation, broken output, permission refusal and cleanup failures take
precedence over exit 4. Without a schema the validation field is absent.

With a ChatGPT subscription, type a plain prompt and press Alt+I.
Press F2 in the panel to paste an image from your desktop clipboard.
If the clipboard is unavailable, attach a project file by path. Enter
the path and press Enter, or F9 on Windows. The same key sends the draft.
Open Alt+I again to review the names and dimensions.
Use ↑ and ↓ to select, Delete to remove and Esc to return.

```sh
kuru --provider codex run "Compare the diagrams" --image first.png --image next.jpg
```

Repeat `--image PATH` for ordered images under the selected workspace.
The `file_read` policy applies. A headless refusal ends with
`permission_required` or `permission_denied` in the final JSON line on
stderr (status 3). Invalid files give `image_rejected` (status 2). Use
PNG, JPEG, still GIF or still WebP up to 20 MiB each. Clipboard bitmaps
in the desktop's native format can transfer up to 128 MiB. Images scale down
proportionally to fit 2048 × 2048. Kuru reports the reduction. A prompt
can hold up to 1,500 images, 14 MiB of prepared Base64 data and 128 MiB
of decoded pixels. Smaller model and context limits still apply. Repeat
the same images in order for exact retry. Check pixels for secrets before
sending. They remain in conversation history and typed exports.

Use the ChatGPT subscription route for [web search](./tools#web-search).
In a turn, the default permission prompt shows the proposed query. A direct
`kuru tool web_search` command cannot start a hosted search. A missing
grant or denial exits with status 3, empty stdout and a JSON error on stderr.

When a part uses `ask_user`, the **Public question** panel shows its
question. Review each page and press F9 to send your answer. Esc or
Ctrl+D dismisses it and Ctrl+C interrupts the turn. The part's name,
question and response join the public transcript. Never enter secrets.
Answers grant no tool permissions and stay out of composer recall.

The input is a single field such as `{"question":"Which release?"}`.
Questions can contain up to 2,048 bytes and answers up to 4,096.
Direct, headless and remote submissions receive
`{"status":"unavailable"}` without waiting.
An explicit deny makes a direct call exit with status 3 and report
`permission_denied` on stderr with empty stdout.

With a ChatGPT subscription a part can use `image_read` to see a
project image. The prepared pixels go to the calling part and remain
in its private history. A direct command prints the image format, sizes
and scaling flag. It does not print the pixels or send them to a model.

```sh
kuru tool image_read --args '{"path":"diagram.png"}'
```

If a direct `image_read` or `lsp` call needs permission, the command
leaves stdout empty and exits with status 3. The final JSON line on
stderr includes `tool`, `message` and `error`. An unresolved ask reports
`permission_required`. An explicit denial reports `permission_denied`.

For an unconfirmed destination, memory startup notices may appear first.
The final stderr line is a JSON object with a message, an action and
`error` set to `chatgpt_destination_unconfirmed` for ChatGPT or
`provider_destination_unconfirmed` for an API connection.
[Review the destination](/guide/authentication#review-a-destination) in
the terminal before retrying.

An output error does not undo an accepted effect or completed turn. Resume the
same session with the same `--turn-id` and exact composed input to recover an
already completed result without replay. Kuru refuses ambiguous retries after
possibly dispatched work; it does not retry automatically. If completion wins
Ctrl-C, its accepted result remains completed, even when later output is
interrupted.

## Global options

| Option                    | Effect                                                                                                     |
| ------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `-C`, `--directory PATH`  | Select the project directory                                                                               |
| `--config PATH`           | Add a final configuration-file layer                                                                       |
| `-c KEY=VALUE`            | Override a dotted setting with a TOML value, such as `-c max_rounds=4`. Repeat to set more keys.           |
| `--data-dir PATH`         | Choose a private storage base for all local users                                                          |
| `--profile NAME`          | Choose a [local user](../concepts/data-privacy#local-user-profiles) for this launch                        |
| `--plain`                 | [Read interactive chat in terminal scrollback](#accessibility)                                             |
| `--debug`                 | Add bounded local operational detail for runtime-owning commands                                           |
| `--provider NAME`         | Choose `codex`, `responses`, `anthropic`, `demo` or a [named provider](./configuration.md#named-providers) |
| `--mode NAME`             | Choose a built-in by name or a [file-backed mode](/reference/authored-modes) by exact `@ID`                |
| `--model ID`              | Use a provider model ID. See `kuru models` for advertised IDs.                                             |
| `--effort LEVEL`          | Set model-specific reasoning effort. See `kuru models` for advertised values.                              |
| `--resume ID`             | Resume a saved conversation in its own checkout                                                            |
| `--continue`              | Continue the latest local session here, skipping A2A and MCP sessions                                      |
| `--allow-write`           | Permit built-in file mutation tools                                                                        |
| `--allow-shell`           | Permit shell under the selected profile unless a rule restricts it                                         |
| `--shell-profile PROFILE` | Select `read-only`, `workspace-write` or `unrestricted` (default)                                          |
| `--trust-workspace-once`  | Approve only this command's applicable workspace claims without persisting                                 |
| `--no-dream`              | Disable periodic and session-end dreaming for this invocation                                              |
| `--metrics FORMAT`        | Write a final `text` or `json` operation report to standard error                                          |

Global options can be used alongside subcommands. Choose at most one of
`--continue` and `--resume`, including when they appear on opposite sides of
a command. Use `kuru COMMAND --help` for command-specific arguments.
See [sessions in Git worktrees](../concepts/sessions.md#sessions-in-git-worktrees)
for trust and tool behavior when switching checkouts.

`--turn-id` belongs only to `run`. Use 1–128 UTF-8 bytes with nonblank text
and no control characters. Kuru checks the ID before opening memory, without
trimming or shortening it. Retry with the same ID and exact input in the
original session. Select `--resume SESSION_ID`
or use `--continue` if that session is still the latest in this directory. Output format can
change. The workspace, session and local credential checks still apply. A
completed retry returns the stored result without model discovery, inference,
tool execution or exit dreaming. A changed request conflicts, and Kuru refuses
to replay an unfinished turn that may have dispatched external work. Repeating
a prompt without its ID starts new work.

Some older journals accepted longer IDs. Check session history for those
results instead of shortening the ID, which could create a new turn. In the
TUI, `/retry` can still read the completed result of the last local submission
using its original ID. It does not browse older turns or enable automatic retry.

For runtime-owning commands, `--debug` prints one JSON line naming the resolved
diagnostic ring directory on standard error. The command result on standard
output is unchanged, including for `run --json`. The directory contains the
four-file, 64 KiB-per-file operational ring
`trace-{0..3}.jsonl`; it is separate from durable turn history. Its records
include the shape of each reconciled provider stream — every streamed and
terminal output item's ID, kind, position and text length, never its text.
A turn's tool call refused before dispatch, because its name was not offered or
a pre-tool hook denied it, leaves one status record that omits the tool name,
arguments and any hook reason.

`/memory` remains conversation inspection. `/notes` and `kuru memory notes ID`
return a JSON view with the selected `mode`, canonical `identity`, chronological
`notes`, `requested_limit`, and `truncated`. Exact retained part or relationship
IDs remain readable; names and roles must resolve among active identities. The
CLI command reads only an existing current store and does not start a provider,
tool host, or conversation. Each note includes its stable `sequence` and stored
role. For classified notes the terminal shows the kind and owner, and CLI
output includes the `origin` recorded at creation. Episodes include `derived`
with the owner, session, writing dream and first and last source rows and
turns. For a [digest](../concepts/memory#dream-digests), `derived.direct`
lists the source sequences and `derived.covered` includes earlier sources
with proofs of their wording.
Pass the previous page's `next` value as `--cursor TOKEN` to continue
at the same revision until `next` is null. Changes in recall leave
the note readable. `memory edit` replaces its text and retains the original
in history.
Summaries, other dream notes and conversations remain unchanged and can still
reflect the earlier wording. For private edits, use the terminal notes view
to keep text out of shell history and command arguments. `memory forget`
removes the selected sequence and its origin even if the wording has changed.
It retains earlier revisions. When other digests may still reflect the
removed record, the receipt includes `remaining_digests` and `warning`.

A `transfer` row shows its source and status, including `origin.transfer`
on the command line. Shared wording cannot be edited. Use `f` and F2 in
the notes panel or `memory forget` to remove the current copy. This cancels
a pending delivery and leaves conversation history intact.

Candidate inventory and status are read-only and remain available when a prior
dream transition needs explicit resolution. A missing candidate reports its
operation outcome as unproved; reopening does not settle it. Explicit abandon
requires the exact inspected branch, base, and head and rechecks them under the
memory owner. Changed, active, stale, or uncertain refs remain intact.
These memory commands never promote or replay work. To accept a completed
open dream, use the separate `/dreams` review.
After a lost abandonment reply the CLI asks the owner once for the original
outcome. If that check cannot confirm success, inspect the exact branch with
`kuru memory candidate-status BRANCH` before taking another action.

Legacy inventory and import scope checks can run longer than 30 seconds
while SQLite keeps advancing. If the read stalls, close older writers and
retry. Both checks require ordinary `messages` and `state` tables.

`kuru memory purge --yes` explicitly removes the selected canonical project's
managed current Dolt store, all of its managed revisions, and recognised managed
recovery copies. It retains original/shared legacy SQLite input and migration
snapshots, user exports and backups, other projects, engine cache, and stable
lock objects. It suppresses future automatic import of the selected project from
that shared legacy source. It refuses an active owner, never kills it, does not
rewrite history outside Kuru's managed store, and is not secure erasure. After
memory removal it removes the selected bounded diagnostics ring. If an earlier
purge recorded incomplete work, rerun the same command; it only resumes the
recorded remaining identities.

Project purge leaves [personal memory](../concepts/memory.md#personal-identity)
in place. Use `kuru memory --personal` before `status`, `history`, `notes`,
`forget`, `export`, `backup`, `verify`, `restore` or `purge`. These commands
ignore workspace configuration. `kuru memory --personal purge --yes`
removes the personal store across projects and keeps the identity marker.

Use `kuru memory --separate-store DIRECTORY` before `status`, `history`,
`export`, `backup` or `purge` to select a linked checkout's
[earlier memory](../concepts/memory.md#earlier-worktree-stores).
`kuru sessions --separate-store DIRECTORY` lists its catalog and accepts
the `export` subcommand. No session can write to that separate store.

`kuru memory export [--format json|markdown] [--output PATH]` is provider-free
inspection of the current committed `main` snapshot. Its JSON manifest includes
revision, schema and row counts; Markdown contains the same manifest and each
message, state, context-summary and context-cursor record as JSON. Message
records retain an optional physical session identity, including null for
unattributed legacy rows. It excludes previous revisions, candidate branches, uncommitted
working rows, operations and schema tables. A supplied output path is published
only as a new file after private staging; it never overwrites an existing path.
It does not create memory or import legacy SQLite data for a fresh project.

Close project sessions before `kuru memory seal --yes`. The command
removes the old project store after validation and publication.
Previous backups, exports and SQLite input can still be readable.
Use `--recover-memory` with chat, sessions, run, dream, undo-dream,
project inspection, backup, verification or restore to enter a key
without echo. This does not provision new stores or change personal
memory. See [protection and recovery](../concepts/memory#seal-project-memory).

`kuru memory backup PATH` captures the complete native dataset through the
existing memory owner while other sessions remain admitted. The destination must
be absent. `kuru memory verify PATH` checks the image through an independent
private native restore, including graph, refs and supported schemas. These
provider-free commands print bounded completion metadata, not private records.

`kuru --data-dir NEW_DIRECTORY memory restore PATH` requires an absent target.
Use `--remap-project` when the current canonical workspace differs from the
backup's source. The target receives fresh service credentials and claim
authority, and retains its checked historical session and memory namespace.
Dirty main and usage values are preserved through appended native snapshots
before released migrations. The original image remains unchanged. See
[restorable backups](../concepts/memory.md) for privacy and recovery limits.

## Operation metrics

Use `/metrics` for a table or `/metrics json` for the same snapshot as JSON.
For a final report on standard error, use `--metrics text` or `--metrics json`
with interactive chat, `run`, `dream` or `serve`. For example,
`kuru run "hello" --json --metrics json` leaves the answer on standard output.
Parse the line on standard error with `scope` set to `current_harness`. Other
diagnostics can appear on separate lines. Kuru reports even on failure once
the harness exists.
A closed report destination leaves the command's result unchanged.

The [version 1 JSON schema](/metrics.v1.schema.json) describes a `version`, a `scope` and a
`metrics` array. Each row groups a `name` and `outcome`, with a `count` and
`elapsed_ms` summed in whole milliseconds (`total_ms` in the table).
Durations overlap across parallel
calls and nested work, so the sum can exceed wall time. Missing pairs mean zero.
Only settled work counts, across all sessions in this running harness. Starting
Kuru again resets the counters, even when resuming a session.

| Name               | What counts                                                                                                                                                                                                                                       |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `turn`             | One newly admitted turn. Reusing a completed answer or rejecting input before admission adds none.                                                                                                                                                |
| `tool_call`        | One call when its receipt settles, including refusals and interrupted batch members. Dream suggestions count when submitted for validation, even if the proposal is later rejected.                                                               |
| `provider_request` | One logical completion, including deliberation, compaction and dream work. Context fitting after admission, retry delays and additional sends stay within that operation.                                                                         |
| `provider_retry`   | Each additional HTTP send for a native completion, including after credential refresh, timed until response headers or transport failure. A scheduled retry cancelled during backoff adds none. Catalog and authentication requests are excluded. |
| `dream`            | One manual, periodic or exit consolidation, including failed or cancelled attempts. A successful dream may have rejected proposals.                                                                                                               |

Outcomes are `ok`, `error`, `cancelled` and `interrupted` (work dropped before
a final result). For `provider_retry`, a successful HTTP status is `ok` even
when the stream later fails. Other statuses and transport failures are `error`.
An abandoned send is `interrupted`, including on cancellation. Tool calls can
also be `denied`, `not_started` (zero elapsed time) or `unknown` when an effect
cannot be proved.

The counters stay in memory on this machine and survive diagnostic ring rotation.
They contain no prompts, identifiers, tool arguments, paths, endpoints or error
messages. Use the session usage ledger through `/cost` for tokens and estimated
prices, the durable turn journal for safe retry, `--debug` for extra recent
diagnostic detail and `kuru doctor` for installation health.

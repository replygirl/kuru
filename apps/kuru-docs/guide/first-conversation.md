---
outline: 2
---

# Your first conversation

See who took part in a reply, inspect a file read and add a message while Kuru works.

## Try it offline

After [installing Kuru](./installation), open a project directory and start the demo provider.

```sh
kuru --provider demo
```

Type `/parts` to see the parts and their relationships. Write a message and press <kbd>Enter</kbd>. The demo uses fixed responses. The example below is illustrative. You’ll need a [live provider](./authentication) for answers about your files.

## See who replied

Restorer asks Guardian for help. Guardian reads both files. The two parts agree on a reply.

<figure class="joint-example">
  <figcaption>Example · Internal Family Systems</figcaption>
  <div class="turn">
    <p>Can two parts reply together?</p>
    <div>
      <div class="speaker">Alliance · <span>Restorer</span> + <span>Guardian</span></div>
      <details>
        <summary>Guardian read parts.md</summary>
        <pre>Each part has its own history.
Parts can ask each other for help.</pre>
      </details>
      <details>
        <summary>Guardian read modes.md</summary>
        <pre>Internal Family Systems (IFS)
An alliance can give a joint reply.</pre>
      </details>
      <p>Yes. In IFS mode, parts in an alliance can send one reply if they agree on the wording.</p>
    </div>
  </div>
</figure>

Expand a file name to see its contents. In the terminal, select a call with <kbd>F6</kbd> and expand it with <kbd>F7</kbd>. Use `/drivers` while idle to see [what shaped the reply](../concepts/frameworks#what-shaped-a-reply).

### Meet the pool

The welcome portrait shows the selected framework. With the default bindings, <kbd>Enter</kbd> appears as ↵ in the toolbar. Kuru runs a bounded turn through its peers and returns a response under the selected speaking identity.

Try `/parts` to inspect the active peers and relationships. The starting IFS pool includes Self, two managers, two firefighters, and two exiles. Each role offers a different tendency; Self has no supervisory authority over the others.

The wide layout shows peer activity and relationship membership alongside the
conversation. A narrow pane keeps the conversation and editor central. Each
completed reply shows the returned speaker or relationship and its input/output
token counts for that turn. Tool-call and peer-round limits are named
separately. An empty model response is labeled as a response outcome, while an
older limited result whose cause was not stored is labeled as an unspecified
legacy limit. Activity reports describe routing and phases without exposing
private peer messages; they do not determine the final reply.

If you switch windows, a bell and a “Kuru is ready” popup can tell you when an answer is ready or Kuru needs your permission. This depends on your terminal forwarding focus changes. [Choose a quieter setting](/reference/configuration#terminal-notifications-and-titles) to keep just the bell or silence both.

### Read formatted conversations

Your messages, the provisional draft and completed answers show Markdown headings, quotes, nested lists, task boxes, horizontal rules and pipe tables. Wide cells wrap. In a narrow pane each row becomes a list of fields labelled by their headers. Long headers can appear once in a numbered legend. Bold, italics, strikethrough and inline code work inside lists, quotes and tables. Indented and fenced code stays literal.

Name the language on the opening fence, for example `rust`, `py` or `ts`, to distinguish comments, strings and keywords. Kuru colors the draft before its closing fence arrives. The [terminal palette](/reference/configuration#terminal-presentation) lists languages, size limits and optional overrides.

Simple web links are clickable in recognized, directly attached terminals. In other terminals and multiplexers the address follows the label unless they match. Search finds the original source, including link destinations.

Help, status messages, errors and tool results keep their literal formatting. Images, HTML, mathematical notation, diagrams and footnotes stay visible as source. Session exports and headless output retain the original text.

## Write during a turn

If you remember a detail while Kuru works on your prompt, press
<kbd>Enter</kbd> to add it at the next model request. Tools already
running finish normally. Look for **Waiting to join**, then **you · added**
in the conversation. If the answer finishes first, your message goes next.

For a separate follow-up, press <kbd>F9</kbd>. During a dream or compaction
either key queues the message. The queue shows the order.
Use <kbd>Alt</kbd>+<kbd>J</kbd> or <kbd>Alt</kbd>+<kbd>K</kbd> to select
one, then <kbd>Alt</kbd>+<kbd>D</kbd> to discard it or
<kbd>Alt</kbd>+<kbd>E</kbd> to put it before your draft for editing.
Submit the edit with the key for the timing you want.

Each answer starts the next entry, even if a limit cut the answer short.
Commands such as `/model NAME` wait their turn. Local information,
`/theme` and `/quit` are immediate. Session changes and other pickers need an idle
terminal. Answer review prompts before queueing. If you cancel, work fails,
the session changes or a session picker opens, waiting messages return to your
draft and withdrawn commands appear separately. Quitting discards unsent
entries. See [terminal keys](../reference/commands.md#terminal-keys).

### Make it yours

For a one-shot script, use `kuru run "PROMPT" --json`, or pipe UTF-8 text into
`kuru run`. An argument plus a nonempty pipe sends the argument followed by
separately labeled literal data. Input is limited to 128 KiB before project
authority starts. `--output-format stream-json` gives bounded public status,
replaceable facing-text snapshots and a terminal outcome; it is not a lossless
token stream. Errors, hooks and compaction notices stay on stderr. See
[headless input and output](../reference/commands#headless-input-and-output) for
precedence, gaps, exit codes and exact retry after interrupted output.

The terminal controls show your current choices:

| Key           | Choice           |
| ------------- | ---------------- |
| <kbd>F2</kbd> | Model            |
| <kbd>F3</kbd> | Reasoning effort |
| <kbd>F4</kbd> | Framework        |

The terminal also shows the last prepared request's context estimate and this session's cost estimate alongside the permission counts. An unknown price reads as `cost unknown`, never as a zero charge or a quota, and the figures are the ones `/cost` and `/permissions` report. Very narrow terminals abbreviate that row rather than drop a control.

Type in a picker to filter, use the arrow keys to move, and press <kbd>Enter</kbd> to select. <kbd>Escape</kbd> closes it. Your unsent draft stays in place. Choices persist for this project, including after quitting and relaunching.

Press <kbd>F1</kbd> or enter `/theme` to try a different palette, including
while Kuru works. The highlight previews the colors. Press <kbd>Enter</kbd>
to use them for this run or <kbd>Escape</kbd> to go back. See
[terminal presentation](../reference/configuration#terminal-presentation)
to save a default, make a new palette or follow a light terminal background.

Use <kbd>Alt</kbd>+<kbd>Enter</kbd> for a newline. <kbd>Page Up</kbd>, <kbd>Page Down</kbd> and the mouse wheel read the public transcript, fetching older pages as needed. <kbd>Ctrl</kbd>+<kbd>F</kbd> finds literal, case-sensitive text beyond the viewport; <kbd>Enter</kbd> visits the next match and <kbd>Escape</kbd> restores your previous reading position without changing the draft. During work, <kbd>Escape</kbd> or <kbd>Ctrl</kbd>+<kbd>C</kbd> cancels the operation. While idle, <kbd>Ctrl</kbd>+<kbd>C</kbd> quits.

Type `/mod` to see matching commands and their arguments. Use the arrow keys to
highlight `/mode`, then press <kbd>Tab</kbd> to fill it. Add a space to see the
available modes. Choosing a value fills just that word. Press <kbd>Enter</kbd>
to submit, or <kbd>Escape</kbd> to close suggestions and keep editing. While
work is running, the first Escape closes the list and a second cancels the work.

The composer moves by grapheme, so combining marks and joined emoji stay
together. At the top or bottom line, <kbd>Up</kbd> and <kbd>Down</kbd> browse
submitted prompts, with this session first. <kbd>Ctrl</kbd>+<kbd>R</kbd>
searches these prompts. <kbd>Escape</kbd> restores the unsent draft.
[Project prompt history](../reference/commands#recall-project-prompts)
survives restart and can include pasted text.

On Unix terminals that send bracketed-paste events, large or multiline pastes appear as compact chips while the provider still
receives the exact pasted text. Put the cursor on a chip and press
<kbd>Ctrl</kbd>+<kbd>G</kbd> to expand or compact it, or <kbd>Ctrl</kbd>+<kbd>X</kbd>
to remove only that pasted span. The draft and queue share 128 KiB. A paste that
would exceed the limit is rejected as a whole.

Windows currently receives pasted input as individual console keystrokes. It
does not identify an atomic paste block, so paste chips and whole-block rejection
are unavailable there; review multiline input before sending it.

Cancellation waits for the active operation to settle and keeps your submitted
prompt in the transcript. If an answer completed first, Kuru shows it. Otherwise
Kuru stores a fixed interruption marker that remains visible after later work and
resume. `/retry` reuses only the last submission's exact durable ID, prompt and
target. It can return an already completed result or finish work interrupted
before possible dispatch without duplicating the displayed prompt. It refuses
when an external call may already have been received. Entering another prompt is
new work; Kuru does not retry automatically.

Model, effort and framework pickers open when the current work finishes.

## Review a tool request

Check the operation and its scope. With the default bindings, <kbd>Alt</kbd>+<kbd>1</kbd> allows it once and <kbd>Alt</kbd>+<kbd>4</kbd> denies it. You can keep editing while the review is open.

### Work with files

File reading and listing are available inside the project. You can approve changes without restarting Kuru. In **Auto**, the default, a reviewer can approve a clearly requested edit once. For example, try “Fix the typo on line 3 of README.md.” Kuru asks you if the review is inconclusive.

Press <kbd>F5</kbd>, then <kbd>Tab</kbd> to open **Review**. Switch to **Explicit** to answer unresolved requests yourself, or type `/permissions explicit`. Return with `/permissions auto`. Your rules and saved grants still apply. The [reviewer](/reference/configuration#automatic-review) receives your request and the proposed action, which can include file contents. You can change the reviewer, add guidance or inspect recent decisions.

To keep permission checks on your computer, open `/permissions local`. The [optional local reviewer](/reference/configuration#optional-local-reviewer) takes about 435 MiB to download and handles simple documentation edits and checks. You can skip it and decide later. Your conversation still uses your chosen chat provider.

Unrestricted shell commands ask you by default. You can opt into reviewing them automatically for this session from **Review → Host shell**. If you want to allow writes or shell commands up front, these broader launch options also work where no rule takes precedence.

```sh
kuru --allow-write
kuru --allow-write --allow-shell
```

Shell commands use your account's process permissions, including access beyond the project. [Tools and permissions](/reference/tools) explains these boundaries and configured MCP tools.

Tool calls appear as collapsed cards alongside the turn they belong to. Press
<kbd>F6</kbd> to select a card and <kbd>F7</kbd> to expand or collapse it.
<kbd>F8</kbd> stops a selected running parallel read while the rest of the turn
continues. Your unsent draft stays in place. Shell previews are partial until the call settles.
File changes can show the checked recorded diff, even if the workspace has
changed since the write. Private peer and cognitive arguments and results stay
withheld. Card details are temporary; resumed history does not reconstruct
missing output. See [tool cards](/reference/tools#tool-cards).

Kuru reads applicable ancestor and project-root `AGENTS.md` and `CLAUDE.md` files, with nearer instructions taking precedence. Checked `@relative/file.md` imports can add bounded Markdown sources. When an actor first reaches nested project instructions through an authorized file path, Kuru asks for separate workspace trust before using them. A newly instructed write pauses for replanning before changing the file. See [configuration and workspace trust](/reference/configuration).

## Come back later {#return-to-the-work}

`/quit` ends the session. A fresh launch starts a new conversation while preserving project choices and the peers' durable memories. To continue a specific transcript:

```sh
kuru sessions
kuru --resume SESSION_ID
```

See [sessions and dreaming](/concepts/sessions) for memory consolidation, membership changes, and their controls.

### Start in another project

To try Kuru in a different directory, enter it before launching the demo.

```sh
cd /path/to/project
kuru --provider demo
```

The demo provider needs no credentials or network access. Kuru includes its verified Dolt engine and licenses; first memory use extracts them locally, and later launches reuse the cache. See [local storage](../concepts/memory#local-storage) for details.

Or select the project without changing directories:

```sh
kuru -C /path/to/project --provider demo
```

### Reduce motion

Framework portraits use fixed contours with a slow color cycle. The composer stays still while you type. To make ornament static:

```sh
KURU_REDUCED_MOTION=1 kuru
```

Operation timers and meaningful activity continue updating. No special icon font is needed.

For the complete command list, use `/help` or open [commands and shortcuts](/reference/commands).

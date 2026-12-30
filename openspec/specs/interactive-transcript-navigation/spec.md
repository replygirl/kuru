# interactive-transcript-navigation Specification

## Purpose
Provide bounded selected-session public scrollback, stable reading anchors, literal incremental search and safely owned terminal navigation state without exposing private actor history.

## Requirements

### Requirement: Bounded selected-session public scrollback

The interactive transcript SHALL fetch bounded public pages through the selected-session adapter, retain exact source view/revision/cursor provenance and stable public message identities, and retain only a bounded adjacent-page window plus bounded current-operation/local display state.

#### Scenario: Page through the selected conversation
- **WHEN** the terminal reads saved public messages
- **THEN** Rendering MUST produce viewport rows without representing the complete session by a u16 scroll offset or materializing all wrapped history. Omission notices SHALL distinguish stored public records from projected messages and disclose exact omitted public-record counts where the captured source provides them.
- **AND** Public readers MUST preserve cursor reachability, fork-prefix isolation and revision validation while allowing usable navigation and other-session writes. Sequential issued continuations at an unchanged selected cut SHALL reuse a completed chain proof so metadata work is one initial chain walk plus bounded page work, rather than a full chain walk per page.
- **AND** Any retained proof MUST be view/attachment-local, at most 2 KiB with four positions from two returned pages, retain no bodies or native read resource, and publish only after successful transaction and final response validation. Optimization bounds MUST NOT reject otherwise valid requests.

#### Scenario: Reading beyond the initial page

- **WHEN** a reader navigates a long session beyond the initially fetched public page
- **THEN** bounded older pages become visible with unchanged stored records and exact captured provenance, while evicted pages do not accumulate in the view

#### Scenario: Immutable reader permits another session to write

- **WHEN** a page traverses a long selected-session chain while another session drives the same project
- **THEN** it reads one proven selected-view committed revision outside the mutable writer lock, verifies full chain structure and exact totals using metadata or a completed exact-cut proof, and decodes only the returned bounded page bodies with unchanged public-message privacy checks

#### Scenario: Private or forged continuation

- **WHEN** a continuation names an unreachable turn, another session or a changed revision
- **THEN** it is rejected and the UI shows a stale or unavailable source state rather than exposing unrelated public or private history

#### Scenario: Sequential bounded proof reuse

- **WHEN** a reader follows issued continuations at the same checked selected revision
- **THEN** one complete metadata proof establishes the chain and totals, subsequent pages inspect only bounded requested page metadata and bodies, and unremembered coordinates fall back to full reachability proof

#### Scenario: Cancelled partial read

- **WHEN** a read is cancelled or fails before successful transaction and final response validation
- **THEN** it cannot publish a partial new proof or remove the existing source/privacy checks

### Requirement: Stable reading anchor and distinct follow-tail

Reading mode SHALL retain a stable public/local item identity and wrapped row within that item.

#### Scenario: Reposition a transcript viewport
- **WHEN** the user navigates the conversation or new output arrives
- **THEN** Streaming replacement, new completion notices, variable-height tool cards and resize MUST preserve the selected item and clamp within it when its own layout shrinks. Follow-tail SHALL be a distinct state; new output MUST NOT move a reader who has left it.
- **AND** Transient tool cards SHALL attach through the exact admitted turn/session/view binding rather than projected display names or mutable vector indices.

#### Scenario: Variable height while reading

- **WHEN** a card above a reader expands or a streamed item changes during resize
- **THEN** the reader remains on the same identified item and valid wrapped row, while follow-tail continues to show the current tail

### Requirement: Literal incremental public transcript search

Transcript search SHALL perform case-sensitive literal matching over the selected session's public message text one bounded page at a time.

#### Scenario: Find text in public history
- **WHEN** the user starts or advances a literal transcript search
- **THEN** It SHALL show scanned progress and distinct found, completed, cancelled and stale/unavailable states. Query, session, view and operation epochs MUST prevent stale results from publishing. Search MUST NOT hold the Harness mutex for an entire scan, materialize the complete session, query private actor history or invent unavailable historical transient-card bodies.
- **AND** Cancel SHALL preserve the literal composer draft and prior reading anchor.

#### Scenario: Match outside the viewport

- **WHEN** a literal match occurs in an older fetched public page outside the viewport
- **THEN** the matching public item can be shown at a stable anchor with honest scanned progress and bounded retained search state

#### Scenario: Cancel or source change

- **WHEN** search is cancelled, its query changes, the session changes or the captured revision becomes stale
- **THEN** obsolete work cannot publish a match or a completed no-match claim into the new view

### Requirement: Existing input priority with default mouse navigation

Mouse capture SHALL be enabled by default and restored by the existing terminal ownership guard. Transcript mouse/search/navigation controls MUST preserve approval and instruction choices, picker/rename overlays, recall navigation/cancellation, literal composer editing and U2 card controls. Composer Home/End SHALL retain their existing line-local behavior.

#### Scenario: Modal interaction

- **WHEN** a permission choice, picker or recall overlay owns input
- **THEN** transcript search or scrolling cannot consume its established keys or mutate the literal underlying draft

### Requirement: Safe owned terminal integration

Session titles SHALL contain only the fixed prefix and sanitized bounded
session metadata. Kuru MUST change the title only after saving its actual
previous value through a supported stack or native Windows API. Mouse,
focus, paste, alternate screen, raw mode and owned titles MUST be restored
or restoration attempted on every exit path. Headless execution MUST
emit neither titles nor terminal signals.

#### Scenario: Unsafe text and cleanup

- **WHEN** session metadata contains control characters or terminal initialization, rendering or execution fails
- **THEN** escapes cannot be injected and the session guard restores all acquired state, including the previous title.

#### Scenario: Unfocused completion

- **WHEN** the current operation successfully completes a new turn while the terminal is unfocused
- **THEN** only the configured fixed signal can be emitted, without prompt, answer, tool, path, actor-private text or raw error content.

#### Scenario: Unsupported title mechanism

- **WHEN** Kuru cannot preserve a known previous title
- **THEN** the title is left alone regardless of the notification preference.

### Requirement: Local display items keep their position

Each local transcript item (command output, local notices and errors) SHALL retain the identity of the last persisted-identity item displayed before it, or none when it preceded every record.

#### Scenario: Retain local rows across page changes
- **WHEN** a public transcript page enters or leaves the viewport
- **THEN** Installing a newest, restored, older, newer or search page SHALL re-place each retained local immediately after that anchor when present, preserving relative order among locals with the same anchor; before all public records when it has none; and, when its anchor is absent, before the next later surviving item or else at the end.
- **AND** Local items bound to a now-persisted turn SHALL be replaced by the public record. Page eviction, newer-page insertion, cursor lookup and search MUST count only public items, so interleaved locals cannot change which public records are retained or matched. Local count and byte bounds and their omission accounting SHALL be unchanged.

#### Scenario: Help output after a completed turn
- **WHEN** a user runs `/help` and then submits and completes a turn
- **THEN** the help output stays between the record it followed and the new user message instead of moving above the newest user message

#### Scenario: Anchor outside the newest window
- **WHEN** a local's anchor is no longer in the installed newest page
- **THEN** the local is placed before the first later item that survives rather than re-attached to the tail

### Requirement: Source-aware conversation formatting

The TUI SHALL render user messages, replies and drafts with one width-aware
layout for headings, quotes, rules, task boxes, nested ordered and unordered
lists, pipe tables, links, bold, italics, strikethrough and inline, indented
or fenced code. It MUST preserve line breaks, numbering, escapes, identifiers,
file globs, unmatched markers, literal application and tool output, history,
export and headless text. Structure MUST remain readable without color.

#### Scenario: Mixed lists and inline styles
- **WHEN** an ordered item contains a nested task list and emphasized or quoted text wraps at a narrow width
- **THEN** its number, indentation, checkbox and attachment of continuations remain visible, and styled text preserves inline code literally.

#### Scenario: Tables reflow without losing a match
- **WHEN** a reader pages, searches or resizes across a long table or list
- **THEN** height, visible rows and source matches agree with a fresh layout at that width, including consumed markers, and table cells wrap in columns or stack with header labels without truncation. Long headers may use a complete numbered legend to bound repeated work.

#### Scenario: Partial draft
- **WHEN** a speaker streams an incomplete marker, a code fence and a table in fragments
- **THEN** incomplete constructs remain readable, an established open fence styles code before closing, partial rows cannot resize preceding columns, and a truncated prefix never requires inventing an unseen opening.

#### Scenario: Terminal-only styling
- **WHEN** the same turn is viewed in the terminal, in a session export and through headless output
- **THEN** only the terminal formats the conversation, and its own help, configuration, status, errors, notices and tool data stay literal.

### Requirement: Safe terminal hyperlinks

The TUI SHALL make a label clickable only on a recognized directly attached
terminal for a validated HTTP or HTTPS destination. Multiplexed or unknown
terminals and unsafe or misleading links MUST show the destination in text,
avoiding duplication of a matching label. Message content SHALL NOT write
terminal control sequences.

#### Scenario: Safe label
- **WHEN** a message links a label to a normal HTTPS URL
- **THEN** a recognized direct terminal receives a bounded hyperlink around the label and an unknown or multiplexed terminal shows the URL beside it.

#### Scenario: Untrusted label or target
- **WHEN** a label names another address, or the target uses an unsupported scheme or contains controls
- **THEN** the link stays inert and its sanitized content remains visible.

### Requirement: Select public messages and operate visible targets

A primary click SHALL select a public text message, toggle a card header or
place the caret at a grapheme boundary according to the visible layout.
Keyboard selection SHALL reach the same messages across bounded public pages.
The selection MUST remain visible without animation or color. These controls
MUST preserve draft text and modal ownership.

#### Scenario: Wrapped message, card and composer

- **WHEN** a person scrolls or resizes and clicks a message, card header or composer
- **THEN** the current rows determine the selected message, toggled call or caret position. Card bodies and notices do not select an adjacent message.

#### Scenario: Older public page

- **WHEN** the person navigates beyond the oldest retained text message and back with the keyboard
- **THEN** the previous and next eligible messages come into view with stable source identities. Stale or unavailable pages cannot replace a selection with an unrelated message.

#### Scenario: Prompt ownership

- **WHEN** a permission or instruction overlay owns the screen
- **THEN** only a complete primary click on an enabled choice of that review can answer it. Pointer input cannot operate the covered controls or change the underlying draft or transcript selection.

#### Scenario: Menu ownership

- **WHEN** a picker, path list or command palette owns the interaction
- **THEN** only visible entries and applicable controls respond. Covered conversation targets remain inactive.

### Requirement: Copy only original public text on request

On an explicit copy request the app SHALL send the selected public message or,
without a selection, the latest settled public reply as one bounded terminal
clipboard write. It MUST use original text, exclude private, tool, provisional
and notice content, and never read the clipboard. Feedback SHALL report only
observable delivery. An oversized message MUST be refused before writing with
a visible route to export.

#### Scenario: Formatting and identity

- **WHEN** a reply contains wide characters, Markdown or code and its speaker uses a reserved display name
- **THEN** the terminal receives its original bytes without wrapping, styling, metadata or role labels.

#### Scenario: Unavailable or changed content

- **WHEN** the only visible content is a draft, notice or tool output, or a selected body has changed before verification
- **THEN** no such content is sent. A missing selection cannot silently copy a different message.

### Requirement: Release and reacquire mouse capture

The terminal SHALL support explicit release for native selection and recapture.
It MUST indicate release for its duration, ignore application mouse actions
while released and restore terminal modes on exit and error.

#### Scenario: Native selection and return

- **WHEN** the user releases capture, resizes, retakes capture and exits
- **THEN** the release indicator survives resize, mouse controls resume after recapture and the terminal is restored.

### Requirement: Focused and unfocused turn signals

An unfocused terminal SHALL receive one configured signal per successful
new turn or newly opened permission or instruction review. Focused or
unreported focus, failures, cancellation, commands, replay, stale results
and redraws MUST stay quiet. The default SHALL combine a bell with fixed
content-free desktop wording only on recognized terminals or a known
forwarding path. Unsupported hosts SHALL receive the bell alone.

#### Scenario: Review followed by completion

- **WHEN** a turn starts waiting for permission or instruction review while unfocused, then finishes after the user refocuses the terminal
- **THEN** one signal accompanies the wait. Redraws and the focused completion remain silent.

#### Scenario: Capability and preference

- **WHEN** a new turn completes after focus loss
- **THEN** the default sends one bell and requests the same desktop wording on supported paths. Bell-only sends one bell and off emits neither. No host helper is required.

#### Scenario: Silent outcomes

- **WHEN** an exact retry replays a stored result, a turn is cancelled or the terminal never reports focus loss
- **THEN** no bell or desktop request is sent.

### Requirement: Reversible public prompt folding
The interactive transcript SHALL compact long prompts, show a way to reveal the hidden rows and allow each to be expanded and collapsed by mouse or its current key binding. Folding MUST be local to the display and preserve the underlying public text.

#### Scenario: Inspect a long prompt
- **WHEN** a reader expands or collapses a long prompt
- **THEN** only the targeted prompt changes, its contents remain reachable and the action preserves the draft and active session

#### Scenario: Work with hidden text
- **WHEN** the reader finds a match below a fold or copies a folded prompt
- **THEN** search reveals the match and copying uses the original public text, including content hidden by folding

### Requirement: Direct return to live output
While reading earlier transcript rows the interactive view SHALL offer a visible one-step return to the selected session's latest output. The control MUST disappear when already following the tail.

#### Scenario: Return from an older page
- **WHEN** the reader chooses to jump to the latest messages after paging back
- **THEN** the view shows the newest available public rows, resumes following new output and preserves the draft

### Requirement: Inspect a visible public exchange

The interactive terminal SHALL let the reader inspect an exchange through its visible number, speaker label or activity metadata. The detail SHALL identify the selected exchange using public data and keep the draft, existing copy selection behavior and tool controls usable.

#### Scenario: Reading an earlier exchange

- **WHEN** the reader clicks the speaker or number on an earlier exchange
- **THEN** the detail shows that exchange's public context, omits unavailable facts and closes without switching sessions or submitting text.

#### Scenario: Target moved or covered

- **WHEN** a new projection, resize or blocking prompt supersedes a target
- **THEN** the former coordinates cannot open a different exchange or act through the prompt.

### Requirement: Inspect a sidebar part

The interactive terminal SHALL highlight the chosen sidebar part and show its role and latest attributable public contribution in this session, with an explicit empty or unavailable state. Inspection MUST leave runtime focus, private history and the public transcript unchanged.

#### Scenario: Part selection is local

- **WHEN** a reader clicks a part on the roster at welcome or during a conversation
- **THEN** its stable identity determines selection and public reply attribution even if labels overlap. The selected part remains distinct from activity and addressed recipients.

#### Scenario: Changing context during inspection

- **WHEN** the session or roster changes during a lookup
- **THEN** no stale result can appear under a different part or conversation.

### Requirement: Direct toolbar and menu selection

Visible shortcut labels and menu entries SHALL target the displayed action or choice in the active context. A click MUST keep the existing restrictions on remapping, draft delivery, provider access and review ownership. Clipped, obsolete or hidden targets and released mouse capture MUST NOT trigger a different action.

#### Scenario: Choose a setting

- **WHEN** a reader clicks a toolbar setting and then an item in the filtered picker
- **THEN** the ordinary picker applies the displayed item and the draft stays intact.

#### Scenario: Insert suggestions

- **WHEN** a person clicks a visible command suggestion or file result
- **THEN** the selected suggestion fills the editor without executing a command or reading the selected file.

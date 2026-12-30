# interactive-composer Specification

## Purpose
The interactive composer edits and submits canonical multiline prompts in the terminal with grapheme-safe navigation, reversible selection edits, project prompt recall, literal-preserving paste controls, and bounded scrolling.

## Requirements

### Requirement: Grapheme-safe multiline editing

The interactive composer SHALL move, insert, and delete at extended grapheme-cluster boundaries, including combining marks and joined emoji, while retaining the exact UTF-8 draft. It SHALL support vertical column-preserving movement, line-local start/end, whole-draft start/end, and deliberate multiline insertion. Cursor placement and editing MUST use the same displayed projection and MUST NOT submit a visual label in place of canonical draft text.

#### Scenario: Edit Unicode across line boundaries
- **WHEN** a user moves through and edits a draft containing a combining sequence, a joined emoji, CRLF, and multiple lines
- **THEN** each cursor motion and deletion stays on an intended grapheme boundary and submission contains exactly the resulting literal draft.

### Requirement: Bounded selected-session prompt recall

The composer SHALL recall submitted prompts across runs of this project,
offering the selected session first. Ctrl-R SHALL search literal text in both
directions, highlight a match without relying on color, identify its session
and distinguish no match, loading and unavailable history. Limits MUST be
visible. A late result MUST NOT change a cancelled draft or another session.

#### Scenario: Cancel reverse search with an unsent draft

- **WHEN** a user starts Ctrl-R with an unsent draft, browses matches, and cancels
- **THEN** the exact draft, cursor, selection and paste presentation return with no additional prompt dispatch or durable write.

#### Scenario: Recall after changing sessions

- **WHEN** a user dispatches prompts in two sessions and then recalls from each selected session
- **THEN** each list starts with that session's prompts followed by prompts from other active sessions. Origin follows dispatch even if the answer settles later.

#### Scenario: Search while history arrives

- **WHEN** the user types a query before the project read completes
- **THEN** the current query determines the highlighted preview or a plain no-match state. Only explicit acceptance replaces the saved draft.

### Requirement: Literal-preserving paste chips

The composer SHALL retain accepted paste bytes and line endings in its canonical draft and MAY render a large paste span as a compact chip with byte and line cues.

#### Scenario: Present a pasted block in the editor
- **WHEN** the terminal receives a bracketed paste
- **THEN** Chip ranges SHALL retain the exact pasted UTF-8 byte span even when its boundary combines with neighboring text into a grapheme. Cursor motion SHALL remain on complete grapheme boundaries; chip controls SHALL remain reachable from an adjacent cursor position without widening the stored or removed span.
- **AND** Users SHALL be able to expand or compact a chip and explicitly remove its exact pasted span; surrounding text MUST remain unchanged. An edit intersecting a collapsed chip SHALL reveal its literal text before changing it. A paste that would make the draft exceed 128 KiB SHALL be rejected atomically with a visible notice.
- **AND** Submission MUST pass canonical draft text, including Unicode and line endings, rather than the chip projection.

#### Scenario: Expand and remove a large paste
- **WHEN** a draft contains text around a collapsed multiline paste and the user expands, edits, or removes that paste
- **THEN** expansion changes only the view, an edit reveals the literal span first, explicit removal deletes only that span, and the remaining draft and cursor stay coherent.

#### Scenario: Reject an oversized paste
- **WHEN** a pasted block would exceed the 128 KiB draft limit
- **THEN** no part of the block is inserted and the visible draft remains unchanged with a rejection notice.

#### Scenario: Submit a compact paste
- **WHEN** a user submits a draft containing a collapsed paste chip
- **THEN** the runtime receives the exact canonical draft bytes in their original order, including grapheme sequences and line endings.

#### Scenario: Chip boundaries join neighboring graphemes
- **WHEN** a pasted span begins with a combining mark or joined-sequence continuation that combines with adjacent draft text, and the user expands or removes that chip from a reachable cursor position
- **THEN** cursor motion remains on complete graphemes, expansion changes only the view, and removal deletes exactly the pasted bytes while preserving neighboring bytes.

### Requirement: Clamped composer viewport and modal draft ownership

The composer SHALL keep the cursor visible within the input viewport after editing, paste, and terminal resize, including practical narrow and wide terminal sizes.

#### Scenario: Place the cursor while a draft is active
- **WHEN** the composer handles editing, a modal transition or a resize
- **THEN** Transcript and composer scroll positions SHALL be clamped to current content and viewport bounds after content or size changes. Model and session pickers, instruction review, permission approval, interruption, and session rename SHALL preserve the unsent draft, cursor, and paste spans.
- **AND** Approval controls SHALL retain input priority: choices 1–4 and supported Alt aliases act only while the approval prompt owns input; unavailable choices MUST NOT grant authority or edit the draft, and dismissed modal keys SHALL return to ordinary composer behavior.

#### Scenario: Resize a multiline draft with an overlay
- **WHEN** a user edits a long multiline draft, resizes between narrow and wide PTY dimensions, and opens and dismisses a picker or approval prompt
- **THEN** the cursor remains visible, scroll stays within current bounds, and the exact draft, paste spans, and approval decision remain intact.

#### Scenario: Dismiss an unavailable approval choice
- **WHEN** an approval prompt disables choices 2 and 3, the user presses those keys, denies with 4, then types a digit
- **THEN** the disabled choices neither grant approval nor change the draft, and the later digit is inserted after the prompt is dismissed.

### Requirement: Ordered unsent input during terminal work

The terminal SHALL preserve shell drafts for idle submission. Enter offers an ordinary message to a running prompt. F9 queues it for a separate turn. During other work both keys queue. Show order, previews, waiting state, keys and selection. Support discard and take-back. Keep unsent text out of memory, prompt history, review and model requests. After success, including limited turns, dispatch waiting messages before the queue and new submissions.

#### Scenario: Review takes priority
- **WHEN** an instruction or permission review is pending
- **THEN** queue controls and submission leave the draft and all waiting entries in place, and approval scope is checked again on each later dispatch.

#### Scenario: Separate queued turns
- **WHEN** two prompts were queued for separate turns and another draft is being edited
- **THEN** each dispatches in order with its own turn and review scope, preserving the unsent draft, pasted text and cursor.

#### Scenario: Withdraw an entry
- **WHEN** a person selects a waiting entry and discards it or takes it back
- **THEN** it leaves the queue without dispatch and take-back puts its literal text before the draft. Commands require an empty draft for take-back.

#### Scenario: Stop draining
- **WHEN** work fails, is cancelled, switches the session or account, or opens a picker
- **THEN** messages return in order before the live draft, commands appear in full as withdrawn notices, and no further entry runs automatically.

#### Scenario: Quit
- **WHEN** the person quits with waiting entries
- **THEN** the closing status reports the unsent count, no waiting entry starts and no queue is persisted.

#### Scenario: Two ways to send
- **WHEN** a person uses F9 then Enter on different messages during a held model request
- **THEN** a visible waiting addition precedes the separate queued message. Only the Enter submission may enter the running turn. Slash commands follow the command registry and never join.

#### Scenario: No eligible request remains
- **WHEN** the current turn completes before an offered message can enter
- **THEN** the message starts its own turn once ahead of the separate queue. On cancellation or failure unsent messages return to the draft with their paste data.

#### Scenario: Hook refuses the addition
- **WHEN** the configured pre-turn check denies a waiting message
- **THEN** the reason is visible, the original draft returns for editing and the turn continues. The refused message reaches neither a request nor the queue.

### Requirement: File mentions insert path text only

Typing a mention trigger in the composer SHALL offer a bounded, fuzzy-ranked file and directory picker. Browsing and dismissal MUST preserve the draft and its paste spans. Selection MUST insert just the delimited project-relative path at the trigger, using forward slashes and a trailing slash for directories. Atomic paste events MUST remain literal. The picker SHALL indicate ongoing indexing, empty results, omissions, unreadable entries and incomplete listings.

#### Scenario: Select a path
- **WHEN** the user types the trigger, narrows the list with noncontiguous characters and selects a result
- **THEN** the draft contains the chosen path with clear boundaries, surrounding text remains unchanged, and submitting sends no file contents.

#### Scenario: Cancel while working
- **WHEN** an active turn is running and the user dismisses the picker
- **THEN** the draft and turn are unchanged and the next ordinary cancel remains available.

#### Scenario: Retain literal input
- **WHEN** the user pastes an atomic text event containing the trigger or chooses to type a literal trigger
- **THEN** the composer can send that literal text and the picker cannot silently rewrite it.

#### Scenario: Respect editor capacity
- **WHEN** inserting a path would exceed the shared input limit
- **THEN** insertion is rejected visibly without losing any draft bytes.

### Requirement: Word movement and visible draft selection

The composer SHALL support word motion and deletion, Shift selection,
replacement, deletion, cut and copy across wrapped and multiline text.
All positions MUST respect complete graphemes. Selection MUST remain visible
with color and motion disabled. Ctrl+C SHALL keep its cancel and quit roles.
Only a deliberate clipboard action may send the selected literal.

#### Scenario: Select and replace across lines

- **WHEN** a person extends a selection across wrapping, a joined emoji, combining marks and line endings and types
- **THEN** only the highlighted source range changes. No partial grapheme remains.

#### Scenario: Select a compact paste

- **WHEN** a selected range intersects a compact paste
- **THEN** a destructive edit or clipboard action reveals the literal before acting. A failed cut preserves the draft.

### Requirement: Grouped reversible edits

Bounded composer undo and redo SHALL restore exact bytes, paste metadata,
selection and cursor across typing, erasure, replacement, paste, chip
removal, completion and accepted recall. Adjacent edits of one kind SHALL
group deterministically independent of typing speed. New edits invalidate
redo. Submission and session switches MUST clear prior edit history.

#### Scenario: Correct an entire edit

- **WHEN** a person accepts a completion, replaces text and undoes both edits
- **THEN** each undo reverses one logical edit. Redo restores those edits without changing the queue.

#### Scenario: Cancel or switch

- **WHEN** the person cancels work or changes sessions while a draft exists
- **THEN** the unsent draft survives. Earlier submitted or other-session text cannot return through undo.

### Requirement: Private external draft editing

The interactive CLI SHALL allow Ctrl+O to edit the full literal idle draft through a private file outside file-tool access. It SHALL choose a nonempty VISUAL, then EDITOR, including arguments, then a named native default. Only the invocation environment may choose that command. A validated changed save SHALL replace the draft as one undoable edit without submitting. The CLI MUST remove staging on return, retain the draft on failure and visibly explain the outcome.

#### Scenario: Edit a compact paste

- **WHEN** VISUAL with arguments and EDITOR are both set, and Ctrl+O is pressed with a collapsed paste and an active selection
- **THEN** VISUAL receives the complete original bytes. The edited multiline draft remains unsubmitted and undo restores the original paste and selection.

#### Scenario: Select the editor or default

- **WHEN** VISUAL is absent
- **THEN** a configured EDITOR wins. With neither variable configured, Kuru identifies and launches Notepad on Windows or nano or vi on Unix.

#### Scenario: Protect a failed draft

- **WHEN** the program is missing, exits unsuccessfully, is interrupted or leaves invalid text, an unsafe file or a save exceeding the draft or queued-byte limit
- **THEN** no replacement or partial import occurs. The input, cursor, paste metadata and previous edits remain usable. Temporary files are cleaned up and a cleanup failure is itself reported.

#### Scenario: Keep the editor idle

- **WHEN** work is active or a modal control owns input
- **THEN** pressing the key cannot launch an editor, accept a choice or submit the draft.

### Requirement: Explicit composer shell submission

The interactive terminal SHALL treat a nonempty command after a leading ! in the user's own idle draft as a direct shell request only on explicit submission. It SHALL provide visible help, permission review, cancellation and bounded redacted feedback. It MUST keep shell drafts out of prompt dispatch, queued messages and literal prompt recall.

#### Scenario: Idle submission

- **WHEN** the person submits a draft beginning with ! at the idle composer
- **THEN** only the rest of the draft requests shell authority. Completion shows labelled user command, stdout, stderr and exit status. No provider request or turn starts.

#### Scenario: Text from another source

- **WHEN** command expansion, a repository instruction, skill, model, queued message, headless or piped input yields leading !
- **THEN** it gains no shell escape. Pasting or editing a draft cannot by itself submit it.

#### Scenario: Console paste with a return

- **WHEN** the Windows console delivers a pasted shell line and a carriage return even under an existing allow
- **THEN** the return stays as a newline in the draft. Only an explicit idle F9 press submits it, with an adjacent hint. On terminals with bracketed paste, only a separate Enter press can submit the draft.

#### Scenario: Busy or empty command

- **WHEN** the draft has no command after ! or is submitted while work is active
- **THEN** the text stays in the composer for correction or later explicit submission. It never runs automatically.

#### Scenario: Cancellation and return

- **WHEN** the user cancels a permission question or a running shell operation
- **THEN** the terminal shows the outcome or cleanup uncertainty without echoing raw command text and restores a usable composer after cleanup.

### Requirement: Sign in without leaving a conversation

A signed-out subscription terminal SHALL open with login guidance and keep refused prompts editable. Browser, manual browser and device sign-in SHALL show usable guidance in transient UI. Escape MUST cancel a pending authorization and release callback resources. Authentication material, identifiers, URLs and codes MUST stay out of conversation history, part memory, exports and diagnostics.

#### Scenario: Draft and local controls
- **WHEN** a person submits text while signed out
- **THEN** no turn starts, local controls stay usable, and after sign-in the person can send that draft in the same process and session.

#### Scenario: Interrupted or unsuccessful authorization
- **WHEN** authorization is declined, expired, superseded, cancelled, unable to bind or otherwise unsuccessful
- **THEN** the terminal shows fixed recovery guidance, preserves any current grant and returns waiting messages to the draft.

#### Scenario: Failed desktop handoff
- **WHEN** launch of the browser fails or is disabled
- **THEN** the URL stays visible for manual use, and Kuru never owns or terminates the browser.

#### Scenario: Input during login
- **WHEN** messages arrive before login completes
- **THEN** ordinary approved success sends them in order, while a different account or missing permission returns them unsent for an explicit decision.

### Requirement: Shared waiting order
The composer SHALL track its editable drafts by their control identities and expose the shared order with sender attribution. A client MUST NOT receive another sender's waiting text, gain a command path by submitting text or edit an entry that has already been claimed.

#### Scenario: Add or queue with an attached writer
- **WHEN** the terminal and an authorized writer submit during a turn
- **THEN** both see a consistent order, only eligible additions can join the turn and each remaining entry receives at most one admission.

#### Scenario: Stop waiting
- **WHEN** a turn fails or is cancelled with waiting input from several clients
- **THEN** the terminal recovers only its own unsent drafts and each other client receives the disposition of its own submissions.

### Requirement: Select images on a local draft

A terminal user SHALL be able to attach, inspect and remove project images before explicitly sending the current prompt. The composer SHALL preserve the draft on a failed selection and show a placeholder for selected and submitted images. Attachments SHALL stay with their exact local submission and session. A relay, non-prompt command or later draft SHALL NOT inherit them.

#### Scenario: Failed and removed selections

- **WHEN** a person adds a valid picture, tries an invalid one and removes the original
- **THEN** Kuru shows each outcome and leaves the original draft editable without an image

#### Scenario: A selected file changes before send

- **WHEN** the terminal submits a prompt after the source file was replaced
- **THEN** the reviewed prepared bytes reach the selected recipients in order, and neither the path nor image data appear in queue notifications

#### Scenario: Input and authority remain distinct

- **WHEN** pasted text contains line breaks, a relay submits a matching string or the draft's session changes
- **THEN** no automatic attachment or submission occurs and no other caller acquires those pixels

### Requirement: Paste an image from the local clipboard

Only a deliberate paste-image key in the local attachment panel SHALL ask for a desktop image. Kuru SHALL bind it to the current draft with a visible source and dimensions. The person may review and remove it before sending.

#### Scenario: Select and remove

- **WHEN** the person presses F2 in the image panel with an available image
- **THEN** Kuru adds one checked image, shows any reduction, preserves the text, and sends nothing until the person submits
- **AND** deleting that selection leaves other attachments and text intact

#### Scenario: No usable image

- **WHEN** the clipboard cannot be reached, has no supported image or contains invalid or excessive data
- **THEN** Kuru preserves the draft and previous selections, reports the problem and suggests attachment by path

#### Scenario: Text stays literal

- **WHEN** the person pastes text, edits a path, opens the panel, or presses F2 outside it
- **THEN** that event neither reads clipboard pixels nor submits the draft

#### Scenario: Send after clipboard replacement

- **WHEN** a selected clipboard image changes on the desktop before submission
- **THEN** the reviewed pixels travel with the submitted user message and the normal transcript placeholder appears

### Requirement: Respond to one local part question

The terminal SHALL identify the asking part, present the public question and disclose where a response will appear. The person MUST be able to type an answer, dismiss or interrupt. Answer input SHALL remain separate from permission approval, MCP forms, queued drafts and slash commands.

#### Scenario: Deliberate response

- **WHEN** an acting part asks while the terminal is attached
- **THEN** the person can review the full question before explicitly submitting a nonempty checked answer
- **AND** pasted text, a resize or a stale input event cannot automatically submit a response

#### Scenario: Dismiss or interrupt

- **WHEN** the person dismisses the question
- **THEN** the part receives dismissal and the current turn may continue
- **WHEN** the turn is interrupted with a question pending
- **THEN** the prompt closes without inventing an answer or leaving a waiter for the next turn

### Requirement: Local inspection and stopping of session jobs

The originating interactive terminal SHALL let the person list, read and stop session jobs even when the mode withholds peer access. Operations MUST use only the current session's handles, display bounded redacted text as data and preserve any in-flight turn. They SHALL NOT send command output to a model or grant any part permission.

#### Scenario: Person stops a job

- **WHEN** the person lists jobs, inspects a running handle and requests a stop
- **THEN** the terminal shows its status and new safe output, then confirms stopped or reports unresolved cleanup
- **AND** a later session cannot operate that handle

### Requirement: Direct editor and queue controls

A primary click SHALL operate the displayed composer action and waiting-message controls through the same local editing, submission and queue rules as the equivalent key. Shift-click SHALL extend a draft selection at complete grapheme and paste boundaries. Queue operations MUST identify the visible draft and reject stale selections.

#### Scenario: Select and replace

- **WHEN** a person Shift-clicks in a wrapped editor and types
- **THEN** the visible selection extends from the current caret or existing anchor and only the selected graphemes are replaced.

#### Scenario: Work with waiting messages

- **WHEN** the reader selects a queued row and clicks edit or discard
- **THEN** only that waiting draft is affected. A change in the queue cannot retarget the displayed action to another draft.

#### Scenario: Submit or edit

- **WHEN** a person clicks a displayed send, join, queue or editing action
- **THEN** the ordinary local shortcut handler retains input mode, draft, busy and review restrictions.

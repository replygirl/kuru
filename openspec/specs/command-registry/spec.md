# command-registry Specification

## Purpose
Define the working interactive slash-command catalog, editor completion, and local view controls so help, dispatch and visible behavior stay consistent as later command backends arrive.

## Requirements

### Requirement: Working built-in commands have one registry

The interactive TUI SHALL define every public built-in slash command through one typed registry that supplies its canonical name, usage/help entry, completion eligibility, and dispatch identity.

#### Scenario: Resolve a command name
- **WHEN** the interface lists, completes or dispatches a built-in command
- **THEN** Help, completion, and dispatch MUST agree on the registered names. A command whose backend is not implemented MUST NOT be advertised or completed as working; unknown slash names MUST receive an actionable error without becoming a provider turn.
- **AND** Private review and cancellation tokens MAY remain internal to their active modal flow and MUST NOT appear as public completions.

#### Scenario: Registered command is discoverable and executable
- **WHEN** a user requests help, completes a registered command prefix, and submits that command
- **THEN** the same canonical name and usage are presented and its working handler runs.

#### Scenario: Future command has no handler yet
- **WHEN** a named Phase 2 command's owning backend is not installed
- **THEN** help and completion omit it and submitting its slash name reports an unknown command without a provider request.

### Requirement: Slash completion preserves editor and modal authority

The TUI SHALL offer registered names within the leading slash token and known local values within an argument. Completion MUST replace only the edited token and never invoke a handler. Matching, scrolling and cycling MUST be deterministic and bounded. Approval, instruction review, modal input and history recall MUST retain priority. Plain digits outside a modal prompt remain composer input.

#### Scenario: Ambiguous prefix and arguments
- **WHEN** a user types a slash prefix shared by multiple registered commands and presses completion repeatedly, then edits or enters arguments
- **THEN** the editor cycles only matching registered names in stable order, resets the cycle on editing, and never rewrites the argument text or launches a handler.

#### Scenario: Approval prompt owns input
- **WHEN** an approval or instruction review is active and the user presses a plain choice digit or completion key
- **THEN** the existing modal choice rules apply and the slash-command editor does not intercept the choice.

#### Scenario: Visible matches
- **WHEN** a leading slash name is edited
- **THEN** the list shows usage, summary and, during work, the actual busy policy, using exact, prefix, later name word and summary word order ignoring case and hyphens
- **AND** arrows scroll the visible selection without changing the text, even without colour.

#### Scenario: Enter with a command
- **WHEN** Enter accepts a name match or explicit selection
- **THEN** it runs once through ordinary dispatch or completes a missing required argument's command name
- **AND** ending the session, removing or reversing stored work requires a fully named command or explicit selection. Summary-only hits start unselected.

#### Scenario: Local values and dismissal
- **WHEN** the cursor follows a known name
- **THEN** the remaining usage is hinted and Tab or Enter on a deliberately selected value fills that argument without submitting
- **AND** unselected Enter submits as typed and Esc dismisses suggestions without changing text or cancelling work.

### Requirement: View-only clear and current-session status

`/clear` SHALL clear only the current TUI's visible conversation projection and its row metadata; it MUST retain stored messages, project memory, session identity, usage, and the next-turn context.

#### Scenario: Inspect or clear the active view
- **WHEN** a person invokes the clear or status command
- **THEN** `/status` SHALL report the current session identifier and already available project/runtime selection and usage facts without starting a provider request, opening a new memory store, or claiming an estimate is a bill or quota. Both commands SHALL use the registry and leave the user able to continue the same session.

#### Scenario: Clear then continue
- **WHEN** a session with stored turns runs `/clear` and sends another message
- **THEN** the old rows disappear from that surface, the session and stored history remain intact, and the next turn uses the same context.

#### Scenario: Inspect current status
- **WHEN** a user runs `/status` in an idle session
- **THEN** the TUI shows its current session, project, model, effort, mode, focus and known usage state without a provider call or mutation.

### Requirement: Effective custom entries share the working registry

The invocation-local command registry SHALL combine the built-in catalog with only effective, approved custom prompt entries. Help, leading-token completion and dispatch MUST use that same registry and deterministic collision order. Modal permission/instruction review MUST retain priority over custom-command completion and execution.

#### Scenario: Custom command parity
- **WHEN** an approved custom entry is listed in help, completed from its slash prefix, and invoked
- **THEN** the same name and description identify the captured prompt command at every step.

#### Scenario: Unapproved project entry
- **WHEN** project custom-command authority has not passed exact-root preflight
- **THEN** its name, description and body do not appear in help, completion, dispatch or a provider prompt.

### Requirement: File checkpoint commands are working registry entries

The command registry SHALL expose bounded file checkpoint inspection, one selected file undo and explicit pruning only when their backing handlers are active. TUI and CLI file recovery paths SHALL describe an unresolved receipt honestly, keep file undo distinct from dream undo, and never advertise a placeholder command. A file undo attempt MUST use the same normal file authority checks as a native target mutation.

#### Scenario: Inspect and undo from a terminal
- **WHEN** a user inspects a settled checkpoint and selects its undo in a real terminal
- **THEN** the displayed ID/status/path identify that one edit and the handler reports either a verified restoration or a current-file conflict.

### Requirement: MCP tool inspection is a working registry entry

The shared TUI command registry SHALL register `/tools` only with its working MCP catalog handler. Help, completion, parsing, and dispatch MUST agree, and the handler MUST project the same filtered tools and per-alias disabled, live, stale, or degraded state as `kuru tools` without making a provider request or treating cached metadata as availability.

#### Scenario: Inspect tools in the terminal
- **WHEN** the user invokes `/tools` with live, stale, degraded, and disabled configured aliases
- **THEN** the registered handler renders their bounded filtered catalog and truthful status without starting a turn or exposing resolved header values

### Requirement: MCP authorization commands share one working registry

Kuru SHALL expose per-alias MCP login, status and logout through one typed command family used by CLI parsing and the TUI command registry.

#### Scenario: Resolve an MCP authorization action
- **WHEN** the person selects an MCP login, logout or status action
- **THEN** Help, leading-token completion, argument validation and dispatch MUST agree; these operations MUST run without a provider request or tool execution permission and MUST require the same reviewed configured-alias authority before contacting its resource or authorization server.
- **AND** Login MUST offer browser, no-browser and advertised device behavior truthfully; status and logout MUST remain bounded and redact all credential material.

#### Scenario: Login command parity
- **WHEN** a user discovers, completes and runs MCP login for a configured HTTP alias in the CLI or TUI
- **THEN** both surfaces select the same alias-bound connector operation and present the same flow choices without starting a model turn

#### Scenario: Unknown or ineligible alias
- **WHEN** a user requests MCP status, login or logout for an unknown, disabled, STDIO or unapproved automatically configured alias
- **THEN** Kuru refuses before discovery, credential access or process startup with an actionable bounded diagnostic

### Requirement: Manual compaction is a working registered command

The shared invocation-local command registry SHALL expose `/compact [ID]` only with the real actor-context compaction backend. Help, leading-token completion and dispatch MUST use that same definition. The handler MUST remain a local runtime control, MUST NOT send the slash text as a provider prompt, and MUST retain permission/instruction modal priority and the current session identity.

#### Scenario: Registered compact command
- **WHEN** a user views help, completes `/comp`, then submits `/compact` or `/compact ID`
- **THEN** the same usage is shown at each surface and the bounded manual compaction handler runs without an ordinary prompt turn.

#### Scenario: Invalid target
- **WHEN** `/compact ID` names an inactive, malformed or unknown identity
- **THEN** the command returns an actionable error before snapshot, provider dispatch or cursor mutation.

### Requirement: Working session commands share the registry

When the P11 backend is present, the TUI SHALL define `/new`, `/sessions`, `/resume` and `/export` in the existing typed command registry and SHALL route them to the same typed session catalog, picker, resume and export operations used by the CLI. Help, completion, argument validation and dispatch identity MUST agree; session lifecycle commands MUST NOT become provider turns or bypass reconciliation required by a mutation.

#### Scenario: Session command is discoverable and local
- **WHEN** a user completes and submits a registered session command
- **THEN** help and completion show its canonical usage, the corresponding local lifecycle handler runs, and no provider request is made.

#### Scenario: Failed session command preserves the surface
- **WHEN** a session command names a pending, removed, missing, malformed or uncertain target
- **THEN** the typed diagnostic is shown without changing the current session, durable public transcript or permission state; cancelling an unsubmitted inline rename restores the input saved when its editor opened.

### Requirement: TUI configuration inspection is a working read-only command

The interactive command registry SHALL expose `/config` with no arguments in help, leading-token completion, parsing, and local dispatch.

#### Scenario: Inspect the current configuration in chat
- **WHEN** the person invokes the configuration command in the terminal
- **THEN** The command SHALL display the invocation's captured effective configuration with final-leaf provenance, applying the already-loaded saved project preferences without rereading configuration files or repeating workspace review.
- **AND** It SHALL show current live mode, model, and effort selections separately from the captured configuration and label them as current session state. Saved preference provenance SHALL identify `saved project preferences` only when that preference actually wins.
- **AND** The display SHALL redact secret-bearing configuration values, including MCP environment values, static MCP header values, URL user information, and sensitive URL query values, while retaining configured environment-reference names without resolving them. Bounded output SHALL visibly report omitted or truncated entries.
- **AND** The no-argument form SHALL be local and read-only. It MUST NOT issue a provider request, change configuration or project preferences, invoke a new authority review, open an additional memory store, or perform a memory mutation.

#### Scenario: Discover and inspect captured configuration
- **WHEN** a user requests help, completes `/con`, and submits `/config` in an idle TUI
- **THEN** help, completion, and dispatch agree on `/config`, and the TUI shows captured effective values with the source of each final leaf plus a separate current-session selection section, without a provider request

#### Scenario: Saved and live selections remain truthful
- **WHEN** a saved project preference wins during startup, then a user successfully changes a model, mode, or effort in the TUI and invokes `/config`
- **THEN** the captured projection identifies the winning saved preference and the separate live section shows the successfully selected current value; a refused selection leaves the displayed live value unchanged

#### Scenario: Inspection uses the captured snapshot
- **WHEN** a configuration source changes after the TUI has entered its reviewed session and the user invokes `/config`
- **THEN** the command shows only the already captured effective snapshot and does not reread the changed source or prompt for workspace trust

#### Scenario: Secret-bearing values are redacted
- **WHEN** configuration contains sentinel values in MCP environment entries, static header values, URL user information, or sensitive query parameters, and names for environment references
- **THEN** the displayed configuration contains none of the sentinel values, retains those environment-reference names, and reports safe source provenance

#### Scenario: Oversized inspection is visibly bounded
- **WHEN** effective configuration exceeds the display row or text bound
- **THEN** the TUI renders bounded output and a visible notice identifying that entries or values were omitted or truncated

#### Scenario: Invalid command arguments stay local
- **WHEN** a user submits `/config unexpected`
- **THEN** the TUI explains the supported forms of `/config` without dispatching a provider request or changing session state

### Requirement: Session membership controls
The terminal SHALL let a person inspect public standing and causes, apply a declared event and reverse an eligible change without disclosing contributions or private history.

#### Scenario: A person changes the set
- **WHEN** a person applies an available event and inspects the resulting units
- **THEN** the terminal names the affected identities, standing and cause and provides a way to reverse the change.

### Requirement: Public copy is an interactive local command

The registry SHALL include `/copy` in help, completion and interactive dispatch.
It MUST accept no arguments and use the same terminal write and feedback as
the keyboard copy action. It MUST NOT submit a prompt or dispatch a tool.

#### Scenario: Copy with and without selection

- **WHEN** the person invokes `/copy`
- **THEN** the explicit selection takes precedence over the latest settled public reply. Arguments produce usage feedback without writing.

### Requirement: Busy terminal command policy

The typed command registry SHALL distinguish immediate local information and quit, commands refused while busy because they change the session or sign-in or open a picker, and commands that wait in input order. Refusal MUST explain the reason and preserve the draft. Custom prompts SHALL be expanded at ordinary dispatch. Model, effort and mode selections with arguments MUST affect only later dispatches.

#### Scenario: Interleaved settings
- **WHEN** a model selection waits between two queued prompts
- **THEN** the first uses the existing selection and the second uses the new selection after it succeeds.

#### Scenario: Busy picker
- **WHEN** the person requests a picker or a session switch during a running turn
- **THEN** no action is queued or dispatched, the input remains editable and the terminal explains how to proceed.

### Requirement: Native account commands share help and busy policy

The registry SHALL supply working `/auth`, `/login [--device|--no-browser]` and `/logout` commands with generated help and completion. Status MUST show the same local fields as `kuru auth`, immediately even during work. Login and logout MUST refuse during work, explaining why and preserving the draft.

#### Scenario: Busy status
- **WHEN** the provider is holding a turn and the person requests status, login or logout
- **THEN** status responds without a provider request, login and logout neither queue nor run, and no credential value appears.

#### Scenario: Invalid syntax
- **WHEN** an account command has conflicting options or unexpected arguments
- **THEN** usage appears and the command never becomes a prompt or an authentication operation.

#### Scenario: Local and remote sign-out
- **WHEN** the person submits logout while idle
- **THEN** the terminal stays open, awaits the native logout operation without a confirmation, reports the actual local and remote outcomes, and explains shared sign-out and unaffected environment API keys.

### Requirement: Local theme controls

The shared registry SHALL expose `/theme [NAME]` as a local control,
including while working. The picker SHALL list built-in choices and
captured user themes, preview the highlighted choice, apply on acceptance
and restore on dismissal. It MUST preserve the draft, selection, paste
spans, operation and queued inputs, respect pending reviews and managed
constraints and leave configuration files untouched.

#### Scenario: Preview without losing a draft

- **WHEN** the user opens the theme picker over a draft during work and moves the highlight
- **THEN** the terminal recolors. Escape returns the previous theme and Enter keeps the selected one for this invocation without interrupting work.

#### Scenario: Direct selection

- **WHEN** a user submits a known or unknown theme name
- **THEN** the current invocation applies the known choice or reports the unresolved name. Neither operation calls the provider.

### Requirement: Registered pool inspection

The interactive registry SHALL expose `/parts` and `/relationships [ID]` through help, completion and typed dispatch. When busy, `/parts` MUST show an immediate active roster from the terminal's current state. The relationship picker MUST wait for deliberate submission from idle with a visible refusal that keeps the busy draft editable.

#### Scenario: Inspect while a turn runs

- **WHEN** someone opens the active roster and then tries to select a relationship during a turn
- **THEN** the roster is available without waiting for the harness, the relationship request stays in the draft and neither is queued.

### Requirement: Registered dream inspection

The interactive registry SHALL provide `/dreams [BRANCH]` for reading the live log or inspecting one candidate. It MUST keep busy inspection and interactive `/undo-dream` in the draft with an explanation. Explicit `/dream` SHALL still run a dream with the ordinary queue and automatic publication policy.

#### Scenario: Someone opens the controls while busy

- **WHEN** a turn is running and someone submits a review or undo request
- **THEN** the draft stays editable and no selection or action joins the queue.

### Requirement: Condition inspection and input
The registry SHALL expose idle controls for inspecting the modeled condition, supplying a declared signal and selecting an available frame. The controls SHALL identify modeled data and SHALL NOT infer personal attributes or activate an undeclared source. Explicit reset SHALL restore declared inputs for the selected scope using the observed revision and MUST preserve existing holds and records of unknown format.

#### Scenario: A person supplies a signal
- **WHEN** a named signal and an explicit confidence are submitted while idle
- **THEN** the person can inspect the signal, estimate, confidence and rule separately without creating a provider turn.

#### Scenario: A mode replaces a saved signal or frame
- **WHEN** the saved inputs no longer fit the current declaration
- **THEN** ordinary reads report the mismatch and offer `/condition reset`
- **AND** a successful reset reports the scope and current defaults without sending a prompt or asserting a new signal.

#### Scenario: Unknown or changed data
- **WHEN** reset encounters an unknown record shape, uncertain signal history or a competing write
- **THEN** it refuses to overwrite the record.

### Requirement: Inspection of expression
The terminal SHALL make the drivers of a configured reply, face state and speaking rule inspectable. Any face revision SHALL be explicit and session-local. Passive observation SHALL be available only by deliberate request where declared.

#### Scenario: Inspect a prior reply
- **WHEN** the person changes the current face and inspects an earlier reply
- **THEN** the recorded presentation is unchanged and no actor request is made by inspection.

### Requirement: Browse project memory privately

The interactive `/memory-history` command SHALL let a person compare revisions, inspect stored note or compaction origins and explicitly review a selective revert. Kuru MUST keep all browser selections and displayed evidence out of prompts, tool results, transcript and composer history. It SHALL preserve the direct writer report at `/memory-history HASH`.

#### Scenario: Compare named revisions

- **WHEN** someone selects a main revision or retained candidate and compares it with another selection
- **THEN** the bounded result identifies both exact endpoints, owners, record kinds and omissions
- **AND** candidate comparisons stay read-only and omit excerpts
- **AND** origin inspection selects the side where the record is present and distinguishes operations, turns and unknown writers.

#### Scenario: Confirm selected work

- **WHEN** someone opens a revert for a part from an earlier main revision to the displayed live head
- **THEN** the browser names each proposed change, supports keeping any current wording and requires individual choices to forget later notes or restore missing ones
- **AND** cancellation makes no change
- **AND** an explicit confirmation presents each outcome, including the individual forget receipts and retained history.

#### Scenario: Selections become stale

- **WHEN** an endpoint changes, a page fails or a previous mutation remains unresolved
- **THEN** Kuru gives safe recovery guidance without silently selecting a newer head, replaying a write or offering candidate publication
- **AND** attempting to open the interactive browser while busy leaves the command in the draft.

### Requirement: Private state timeline inspection

The project memory CLI and the parts and relationships review SHALL provide bounded timeline inspection for one selected identity, including older reports. The CLI SHALL let the person explicitly forget a selected sequence and receive the existing retained-history receipt. Inspection and removal MUST work without a provider.

#### Scenario: Inspect an archived identity

- **WHEN** a person opens the timeline for an archived part or inactive relationship and requests older rows
- **THEN** the viewer preserves that exact identity and distinguishes the recording session, turn or operation and time.

#### Scenario: Remove a report deliberately

- **WHEN** a person uses the report selector on the memory forget command
- **THEN** only that report is selected, the receipt names the identity and sequence, and another memory selection cannot be combined with it.

### Requirement: Review and remove an episode through notes

Private notes inspection SHALL distinguish a sourced episode from plain notes and context summaries. The command line SHALL support bounded earlier pages with retained revision and checked identity, mode and scope. The person SHALL be able to forget one episode by its existing note sequence.

#### Scenario: Earlier page after another write

- **WHEN** the person continues a notes page after its project changed
- **THEN** rows refer to the pinned history with the earlier revision identified
- **AND** changing the owner, mode or scope cannot transfer that cursor

#### Scenario: Inspect a separate personal address

- **WHEN** a person selects personal notes with no provider configured
- **THEN** private inspection can page the recorded summaries without opening project history or authorizing a conversation

### Requirement: Explicit terminal choice persistence

The interactive command registry SHALL offer `/config set` for the same choices, targets, validation, publication and precedence as `kuru config set`. A successful publication SHALL be followed by the normal live selection path, reporting file and session outcomes separately. Ordinary picker and choice commands SHALL leave files unchanged and disclose any higher source that masks a remembered selection at a fresh launch.

#### Scenario: Save a live choice

- **WHEN** the person requests a valid file choice through the terminal
- **THEN** the result names the written file, the current selection and any known higher source, without replacing the captured inspection view

#### Scenario: File refusal

- **WHEN** the requested edit is refused
- **THEN** the live choice and remembered preferences stay unchanged

#### Scenario: Shadowed picker

- **WHEN** the user changes a choice through a picker and a local file still pins it
- **THEN** the live change applies and the message identifies that file as a source for a new launch

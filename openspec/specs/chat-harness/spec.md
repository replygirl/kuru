# chat-harness Specification

## Purpose
Provide conventional terminal and scripted chat interfaces to the peer runtime,
with discoverable model, effort and framework selection, persistent sessions,
layered configuration and responsive cancellation.

## Requirements

### Requirement: Conventional interactive and scripted chat

The application SHALL provide a terminal chat interface with model, effort and mode controls, status, visible parts and relationships, input, cancellation, and a scripted run command with JSON output.

#### Scenario: Start a chat from the command line
- **WHEN** a person launches Kuru interactively or from a script
- **THEN** After actual writable project memory is available, a pending first-run memory notice SHALL be written and flushed to stderr before headless runtime work, or shown as a status-line indicator in the first successful completed TUI draw and recorded only after that draw and before input admission.
- **AND** The interactive indicator MUST NOT be a transcript entry, MUST NOT expire on the transient-notice timer, and SHALL clear on the first key or paste. Both forms MUST use the escaped actual managed directory, state that memory is kept until removed, and point to `kuru memory --help`, whose long help lists the notes, export, selected-forget, and purge-help controls.
- **AND** The interactive `/status` output SHALL always include the escaped managed memory directory. The notice MUST remain outside model prompts, peer histories, `TurnOutput`, and machine stdout. Help, inspection, configuration, authentication, models, tools, sessions, and missing-store paths MUST NOT open memory merely to show or record it.

#### Scenario: Offline first run
- **WHEN** a user starts a demo conversation without provider credentials
- **THEN** a complete response is produced with inspectable participating peers.

#### Scenario: Pending interactive notice
- **WHEN** a first interactive writable project reaches its completed initial frame
- **THEN** the status line shows the memory indicator with the directory before input, the transcript does not contain it, and the version is recorded only after that draw succeeds.

#### Scenario: Indicator clears on input and stays out of the conversation
- **WHEN** the user types after the indicator was shown and later completes turns
- **THEN** the indicator is gone from the status line, never reappears in the transcript, is not stored as a message, and `/status` still names the memory directory.

#### Scenario: Headless JSON notice
- **WHEN** a pending writable project runs a headless runtime command with JSON output
- **THEN** stdout remains parseable JSON while the notice is flushed on stderr before work and is not repeated after reopening.

#### Scenario: Provider-free undo notice
- **WHEN** a pending writable project runs `undo-dream`
- **THEN** it follows the same stderr-before-work and durable-version boundary without starting a provider.

### Requirement: Layered configuration and project instructions

The application SHALL merge user, ancestor project and explicit local
configuration in that order and reject unknown or invalid options.

#### Scenario: Resolve the active project configuration
- **WHEN** Kuru assembles configuration and project instructions for an invocation
- **THEN** It SHALL
  capture every automatically discovered ancestor `AGENTS.md`, including the
  project root, in outermost-to-most-local order and load only the captured bytes
  into prompts after the applicable workspace approval.
- **AND** It SHALL retain the
  canonical workspace and a one-shot, side-effect-free configuration and
  instruction snapshot with field-level provenance before activating
  automatic-ancestor authority.
- **AND** The snapshot SHALL capture every CLI override,
  including `allow_write`, `allow_shell`, and `no_dream`, before manifest
  derivation and review; no post-snapshot mutation may add or alter authority or
  prompt instructions.
- **AND** Explicit configuration and CLI inputs authorize only
  their own effective leaves; saved preferences remain limited to mode, model and
  effort and cannot add authority. Ordinary model auto-resolution and runtime
  preference application MAY occur after the final snapshot without rereading or
  changing authority configuration or instruction sources.

#### Scenario: Local override
- **WHEN** a project config changes the user default mode and explicit local config changes it again
- **THEN** the local mode is effective while unrelated inherited options remain.

#### Scenario: Ancestor authority pending approval
- **WHEN** an ancestor contributes an effective authority-bearing configuration
  leaf or automatic instruction source without a matching workspace approval
- **THEN** the parsed snapshot remains inspectable but runtime activation and
  instruction injection do not begin.

#### Scenario: Exact reviewed instruction bytes
- **WHEN** an automatic instruction file changes after snapshot creation and
  before runtime construction
- **THEN** that invocation injects the ordered bytes owned by its approved
  snapshot and does not reopen the changed pathname.

#### Scenario: Malformed automatic configuration
- **WHEN** an automatic or explicit configuration file has a read, TOML parse,
  type, or validation error containing fake secrets or terminal controls
- **THEN** Kuru reports only a bounded escaped source label, coarse error
  category, and parser-provided line and column when available, without raw
  parser text, excerpts, values, or control characters.

### Requirement: Durable session continuity

The application SHALL persist a versioned session catalog, settled public transcript identity and session state in the private data directory and SHALL expose exact inspection, resume, deterministic continue and reversible lifecycle operations.

#### Scenario: Open a durable conversation
- **WHEN** the runtime creates or resumes a session
- **THEN** A fresh process MUST reconstruct the selected session's stable public history and mode while resetting session-only grants. A removed session MUST remain retained but unavailable to ordinary resume/continue until restored, and P11 MUST retain the existing single conversation-driver boundary until the separate live-session admission change lands.

#### Scenario: Restart
- **WHEN** a process exits and a new process resumes the same ordinary session
- **THEN** its typed public conversation, settled speaker and turn identities, mode and peer topology remain available while session-only grants do not carry over.

#### Scenario: Continue after another session changes
- **WHEN** a fresh process requests continue after multiple sessions were created, renamed or removed
- **THEN** it selects the durable most recently updated nonremoved session and reports the exact selected identity before accepting input.

#### Scenario: Removed session requires restoration
- **WHEN** a caller tries to resume a removed session
- **THEN** the application reports its retained removed state and the explicit restore path without deleting data, silently restoring it or starting a provider request.

#### Scenario: Launch with private data beneath the selected directory
- **WHEN** Kuru opens a working directory that contains, equals or lies beneath its private data directory
- **THEN** it uses the selected directory's canonical project identity for conversation and resume. Its built-in file tools exclude private data wherever the workspace is opened.

### Requirement: Expressive responsive terminal presentation

The terminal interface SHALL provide a coherent visual identity with distinct
framework scenes, readable conversation and a unified composer pairing model,
effort and framework values with their selector shortcuts.

#### Scenario: Render the conversation and controls
- **WHEN** the terminal lays out the active framework and conversation
- **THEN** It SHALL avoid redundant
  panel labels, preserve editing/cancellation on narrow screens, and distinguish
  decorative geometry from factual actor activity and relationship membership.
- **AND** The standing composer controls SHALL also carry, in the same frame, the last
  prepared request's labelled context-use estimate with its window provenance and a
  labelled session cost estimate, beside the permission-grant counts. Those figures
  SHALL be the ones `/cost` and `/permissions` report.
- **AND** An unknown price SHALL read
  as unknown, never as a zero charge, an invoice or a quota. A width too narrow for
  the full row SHALL abbreviate its values rather than drop a control.

#### Scenario: Changing frameworks
- **WHEN** a user previews or selects IFS, polyvagal, Freudian or Jungian mode
- **THEN** the corresponding scene has a distinct geometry and accurately named
  members, and the selected value remains visible beside its control.

#### Scenario: Complete interaction states
- **WHEN** the interface moves through empty, composing, working, completed,
  cancelled or failed states, including in a narrow pane
- **THEN** the composer, current selections and meaningful operation feedback remain
  legible without changing draft content or cursor position.

#### Scenario: Conversation in a split pane
- **WHEN** a terminal is resized between wide and narrow layouts
- **THEN** messages, the editor and essential controls remain usable and a wide
  layout exposes the pool and its relationship membership.

#### Scenario: Peer activity
- **WHEN** peers deliberate, exchange messages or become the speaking identity
- **THEN** the interface distinguishes participating identities and their activity
  using labels and color without displaying private histories.

#### Scenario: One frame carries the session's operating facts
- **WHEN** a completed frame is inspected at a practical narrow or wide terminal
  width after a prepared request
- **THEN** model, effort, mode, session cost, context use and permission state are
  all present in that frame, the cost and permission values match `/cost` and
  `/permissions`, and an unknown price reads as unknown rather than as a zero
  charge or a quota.

### Requirement: Bounded and optional motion

The terminal SHALL enable quiet ambient color animation independent of input.
Editing SHALL NOT trigger decoration, restart its phase or accelerate its cadence.
Contour glyphs and positions SHALL remain fixed. Idle animation SHALL run at no
more than four frames per second; factual work indicators at no more than 12.5.
The startup reduced-motion override SHALL preserve static ornament and meaningful
state labels. Ambient decoration SHALL NOT invent actor activity.

#### Scenario: Settled idle interface
- **WHEN** the interface is idle and then the user edits or pastes input
- **THEN** only the draft and relevant editor feedback change; quiet ambient color
  continues on its existing clock without bursts, glyph flicker or new marks.

#### Scenario: Reduced motion
- **WHEN** KURU_REDUCED_MOTION=1 is set at launch
- **THEN** ambient ornament remains static while meaningful state and input
  updates remain available.

#### Scenario: Stable contours
- **WHEN** time advances through an ambient cycle without runtime events
- **THEN** contour characters, actor names and their positions remain identical,
  with only a gradual low-contrast color change over a 24-second period.

### Requirement: Durable interactive project preferences

Interactive mode and provider-specific model/effort choices SHALL persist outside
tool roots for the canonical project directory and survive a fresh process launch.

#### Scenario: Resolve the saved project selection
- **WHEN** an interactive invocation reads or changes a project preference
- **THEN** Remembered interactive choices SHALL override user/ancestor project defaults;
  explicit local configuration and CLI flags SHALL override those choices for that
  invocation without silently replacing them. Model/effort choices SHALL remain a
  consistent provider-specific pair, including an explicitly cleared effort.
- **AND** Preference
  writes SHALL be atomic and report failure without partially changing live state.

#### Scenario: Quit and relaunch
- **WHEN** a user changes mode, model or effort, quits and launches again in the same
  directory using the same data store
- **THEN** the choices are restored in a new conversation without requiring --resume.

#### Scenario: Temporary override and project isolation
- **WHEN** a remembered selection is overridden explicitly for one launch or another
  project is opened
- **THEN** the override takes effect only for that invocation and each project's
  remembered choices remain intact.

#### Scenario: Existing session and failed write
- **WHEN** an existing session is resumed or a preference write fails
- **THEN** resumption keeps that session's framework without rewriting preferences,
  and failed writes leave both live choices and saved values consistent.

### Requirement: Asynchronous terminal event scheduling

The interactive TUI SHALL consume native terminal input through one asynchronous
event stream and MUST NOT combine that stream with synchronous terminal polling
or reads.

#### Scenario: Schedule a terminal update
- **WHEN** the terminal is awaiting input or asynchronous work
- **THEN** Terminal input, typed dispatch completion, bounded runtime activity and
  the animation deadline SHALL wake the loop independently and receive bounded fair
  service. Native resize and terminal input that become ready together MUST both be
  consumed without requiring a later unrelated terminal event.
- **AND** Runtime activity MAY
  decorate presentation but MUST NOT complete a turn, replace a typed result, or
  indefinitely extend the activity drain performed before typed completion.
- **AND** Normal explicit cancellation MUST signal the active operation, await its typed
  settled result, apply an authoritative completed answer when that answer won, and
  only then fence the old generation.
- **AND** Terminal input EOF, terminal read failure and
  rendering failure MUST terminate through one cleanup boundary that signals and
  awaits a TUI-owned dispatch job when its cancellation token is available, or
  aborts and awaits the job when no such token remains.
- **AND** That boundary MUST stop
  nested runtime actor/provider work before native terminal state is restored and
  MUST NOT request exit dreaming. Activity-channel closure SHALL only disable
  activity reception and MUST NOT complete work, terminate the session or create a
  busy loop.

#### Scenario: Typed completion wakes an idle terminal

- **WHEN** a same-generation command or turn result becomes ready while no terminal input or animation tick is ready
- **THEN** the TUI applies that typed result without waiting for an unrelated polling interval, refreshes runtime presentation after the result, settles the operation and renders the completed state.

#### Scenario: Continuously ready sources remain fair

- **WHEN** terminal input or runtime activity remains continuously ready while a typed completion or elapsed animation deadline is also ready
- **THEN** the completion or deadline is serviced within one bounded scheduler rotation, and pre-completion activity receives are capped by a bounded snapshot of the queue length, including lag notifications.

#### Scenario: Resize and pasted input arrive together

- **WHEN** a native terminal resize and bracketed-paste input become ready in the same poll cycle
- **THEN** the sole asynchronous terminal stream reports both events without requiring a subsequent key, resize, or timer event.

#### Scenario: Stale and decorative events cannot complete a turn

- **WHEN** activity is lagged or closed, or a typed result arrives for an obsolete generation after settled cancellation
- **THEN** lag is represented only by the bounded activity notice, closure disables that source, and the stale result changes no current completion, runtime snapshot or operation state.

#### Scenario: Terminal input or rendering fails during work

- **WHEN** the sole terminal stream returns EOF or an error, or terminal drawing fails while a dispatch job is active
- **THEN** the TUI signals and awaits that job when its cancellation token is available, otherwise aborts and awaits it, performs non-dream runtime shutdown until nested actor/provider work is stopped, reports the original terminal failure with any cleanup failure as secondary context, and restores the native terminal modes it changed.

#### Scenario: Explicit cancellation remains ordered

- **WHEN** a user cancels an active turn and then submits another turn
- **THEN** the TUI signals cancellation, awaits and applies the typed interruption or winning answer, projects queued activity before settling and refreshing the operation, fences the old generation, and admits the next turn without a late old-generation result.

### Requirement: Durable idempotent turn lifecycle

The harness SHALL offer a controlled turn entrypoint with a bounded caller-supplied turn ID and an explicit cancellation token while retaining convenience entrypoints that create fresh IDs and tokens.

#### Scenario: Track a turn by identity
- **WHEN** Kuru receives a request to run or resume a turn
- **THEN** Turn identity SHALL be scoped to the canonical project and session. Within that scope the harness MUST compare the exact prompt and raw target before reusing an ID.
- **AND** A completed matching ID MUST return its stored authoritative `TurnOutput` without another provider, tool, cognitive, or A2A dispatch; mismatched reuse and a possibly dispatched incomplete turn MUST fail explicitly rather than replay. The same ID MAY identify an independent turn in another session.

#### Scenario: Completed retry
- **WHEN** a caller repeats a completed turn ID with the same session, prompt, and target
- **THEN** the harness returns the same authoritative output without another provider or tool invocation or another transcript row.

#### Scenario: Mismatched or uncertain retry
- **WHEN** a caller reuses an ID for a different request or for an incomplete turn that may have dispatched external work
- **THEN** the harness reports the mismatch or uncertain status and performs no provider, tool, cognitive, or A2A dispatch.

#### Scenario: Session-scoped reuse
- **WHEN** two sessions in the same project use the same turn ID for independent requests
- **THEN** each session journals and completes its own turn without a global ID conflict.

### Requirement: Explicit cancellation and answer boundary

The runtime SHALL propagate one cancellation signal through turn admission, actor queue and semaphore waits, provider asks, built-in and MCP tools, cognitive calls, A2A, and dreaming.

#### Scenario: Resolve cancellation against settlement
- **WHEN** a turn can still receive a cancellation while work is pending
- **THEN** Once a memory mutation is accepted, it MUST finish or reconcile before another mutation; owned subprocess cleanup MUST remain independent of the cancelled caller. A turn SHALL become complete at its durable ended checkpoint before response publication and periodic dreaming. Cancellation after that boundary MUST preserve and return the completed answer.
- **AND** `TurnOutput` SHALL retain its existing JSON shape, with its event trace frozen at the answer boundary; later dream events are maintenance activity.

#### Scenario: Cancellation loses or wins the completion race
- **WHEN** interactive cancellation settles before the ended checkpoint
- **THEN** the TUI reports an interrupted turn whose user prompt remains in conversation history and permits the next operation.
- **WHEN** the ended checkpoint settles first
- **THEN** the TUI displays the authoritative answer even if cancellation or periodic dream shutdown follows.

#### Scenario: Post-answer dream stops
- **WHEN** periodic dreaming fails or is cancelled after the ended checkpoint
- **THEN** the completed `TurnOutput` remains retrievable and dream diagnostics appear only as later maintenance activity.

### Requirement: Bounded shutdown dreaming

An eligible exit dream SHALL continue while progressing, without an aggregate deadline. Kuru MUST await actor, hook, tool and memory cleanup after completion, provider failure or cancellation. A silence deadline or lost channel MUST NOT be treated as proof of cleanup. Dream writes SHALL retain existing candidate validation, publication and recovery rules.

#### Scenario: Shutdown dream exceeds its deadline
- **WHEN** a provider stalls until transport silence detection reports failure
- **THEN** the dream ends with the provider failure and Kuru attempts all cleanup, preserving evidence of any unconfirmed settlement.

#### Scenario: Progress continues
- **WHEN** an exit dream keeps making progress beyond 30 seconds
- **THEN** the clock leaves the dream running until it completes, is cancelled or encounters a reported failure.

### Requirement: Dream candidate resolution

Dream failure or cancellation SHALL settle accepted candidate writes before it
explicitly abandons the candidate, and abandonment cleanup SHALL continue in an
owned worker if its caller stops waiting.

#### Scenario: Resolve a pending dream
- **WHEN** a dream creates or encounters a candidate revision
- **THEN** Process loss or abnormal termination
  without a completed explicit transition MUST leave the ordinary candidate
  recoverable. A confirmed fast-forward SHALL remain the authoritative promoted
  outcome even if later candidate-ref cleanup is incomplete, so cleanup failure
  MUST NOT suppress live runtime publication.

#### Scenario: Settled dream is abandoned

- **WHEN** a dream fails or observes cancellation after creating its candidate
- **THEN** accepted writes settle before explicit abandonment, exact resolved-ref cleanup is attempted without replay, and an unconfirmed result remains recoverable.

#### Scenario: Promotion wins cleanup failure

- **WHEN** the candidate fast-forward is confirmed but candidate-ref cleanup fails or loses its reply
- **THEN** the runtime publishes the promoted topology and memory exactly once while retained cleanup state remains safe to retry.

#### Scenario: Process stops without explicit resolution

- **WHEN** a process stops while an ordinary candidate has no durable promotion or abandonment transition
- **THEN** the candidate branch and its private history remain intact and startup does not delete or promote it.

### Requirement: Reachable exact retry and durable interruption presentation

The scripted `run` command SHALL accept an optional bounded caller turn ID, and
the TUI SHALL offer `/retry` only for its single last durably retained local
submission.

#### Scenario: Inspect an interrupted turn and retry
- **WHEN** the interface encounters a turn with an existing journal record
- **THEN** A new local submission MUST atomically retain its exact ID, prompt
  and raw target with the started journal and sole user transcript row; retry MUST
  reuse that tuple without replacing it. A completed retry MUST perform no new
  provider/tool work and MUST NOT duplicate the displayed or durable user/answer
  pair.
- **AND** A possibly dispatched incomplete turn MUST refuse retry without side
  effects. A2A message-ID idempotency SHALL remain separate and MUST NOT replace
  the local TUI reference.
- **AND** When an admitted turn settles without a completed output, one fixed nonsecret
  interruption marker MUST be committed through the journal/transcript path and
  remain visible after later turns and resume. The marker MUST NOT claim that
  external work was absent or rolled back and MUST be excluded from provider
  conversation context. Repeated settlement MUST NOT duplicate it.
- **AND** If the ended
  answer checkpoint wins a race, the authoritative answer SHALL be shown and no
  interruption marker added.

#### Scenario: Completed last-turn retry
- **WHEN** `/retry` or `run --turn-id` exactly repeats a completed local submission in its original session
- **THEN** the stored output is reused with zero provider/tool calls and no duplicate transcript or TUI pair.

#### Scenario: Unsafe last-turn retry
- **WHEN** the retained turn may have dispatched external work
- **THEN** `/retry` refuses without calls and explains that a new submission is new work.

#### Scenario: Safe pre-dispatch retry
- **WHEN** a retained turn was interrupted before possible dispatch
- **THEN** `/retry` may complete that same logical turn without another user row, retaining the earlier interruption marker.

#### Scenario: Persistent interruption
- **WHEN** an interruption settles and later work completes or the session is resumed
- **THEN** exactly one Kuru interruption marker remains in the transcript without entering provider context.

#### Scenario: Completion wins cancellation
- **WHEN** the ended checkpoint commits before cancellation is reconciled
- **THEN** the committed answer is returned and displayed without a false interruption marker.

### Requirement: Ephemeral selected-speaker preview

The runtime SHALL expose bounded replaceable text and visible-summary snapshots
only for the selected outward-facing speaking invocation, including a selected
relationship speaker.

#### Scenario: Display an answer in progress
- **WHEN** the active speaker begins a provider request
- **THEN** Deliberation, consultations, dreams, raw reasoning and tool
  fragments MUST NOT appear in that preview. Each speaking request round SHALL
  replace prior provisional content. The TUI SHALL show a partial-line tail and a
  separate visible-summary or truthful activity region without adding either to the
  saved transcript.
- **AND** Coalescing preview updates MUST preserve responsive input,
  cancellation and terminal-result handling.

#### Scenario: Delayed outward reply

- **WHEN** the selected speaker streams text and an explicitly visible summary
  while other identities perform private requests
- **THEN** a real terminal displays provisional text and summary before terminal
  completion, without any private peer, consultation or dream text.

#### Scenario: Bounded burst and resizing

- **WHEN** stream updates exceed paint cadence or the terminal resizes between
  120, 80 and 40 columns
- **THEN** the preview retains a bounded usable tail, identifies truncation, and
  the composer, cancellation and eventual completed response remain usable.

### Requirement: Preview settlement and stale-operation fencing

Preview identity SHALL include admitted turn, speaking request round and
monotonic sequence; the TUI SHALL additionally fence updates by its active
operation generation.

#### Scenario: Reconcile the draft with the active operation
- **WHEN** the terminal receives a preview or a settlement for a turn
- **THEN** Cancellation, quit, a new operation and final completion
  SHALL clear provisional state and reject late snapshots. Only the authoritative
  completed turn SHALL enter the transcript and existing final-only CLI output. An interrupted preview MUST NOT be journaled, replayed on resume or returned as
  a completed exact retry.
- **AND** Existing completed-checkpoint precedence over a racing
  cancellation and possible-dispatch retry refusal MUST be preserved.

#### Scenario: Tool-loop preview replacement

- **WHEN** an outward request proposes tools and another speaking round follows
- **THEN** the next round replaces the earlier draft, and final completion appears
  once with no duplicated preview text in stored history or turn output.

#### Scenario: Cancel and late update

- **WHEN** a provisional reply is cancelled and an old snapshot arrives after a
  new operation starts
- **THEN** it cannot alter the new preview or transcript, and resuming the session
  shows only existing durable conversation and interruption state.

#### Scenario: Exact completed retry

- **WHEN** a completed turn is retried or read through scripted JSON output
- **THEN** its authoritative saved output is returned without another inference
  dispatch or a replayed preview.

### Requirement: Foreground tool approval and permission review

The attached interactive terminal SHALL offer bounded, redacted inline once/session/always/deny choices for an ask decision, showing the exact scope that a session or always grant would cover.

#### Scenario: Review foreground tool access
- **WHEN** the user inspects permissions or a foreground tool requires approval
- **THEN** The default file grant scope SHALL be the validated exact project-relative target; shell, MCP and outbound A2A SHALL show their whole-tool identity. The terminal SHALL expose current permission state through a dock chip and `/permissions` inspection with session/always revocation.
- **AND** A prompt MUST NOT hold a memory transaction or UI lock, and cancellation, quit, a closed approval channel or a newer operation MUST fence a late decision. Headless/scripted output SHALL remain final-only and shall not present an interactive approval prompt.

#### Scenario: Exact-file approval and revocation
- **WHEN** a user approves an asked file operation for this session and later revokes its displayed exact-file scope through `/permissions`
- **THEN** the first checked operation executes, another path receives a new decision, and the revoked scope authorizes no later call.

#### Scenario: Persistent whole-tool approval
- **WHEN** a user approves a displayed MCP, shell or outbound A2A whole-tool scope as always and restarts under the same checked workspace/authority context
- **THEN** the checked grant remains visible and usable until revoked, without rendering raw arguments or secrets.

#### Scenario: Cancellation or denied prompt
- **WHEN** the user denies, cancels or closes an inline request before a decision is applied
- **THEN** no effect is dispatched, the composer remains usable, and a late approval cannot authorize a newer operation.

### Requirement: Inspectable session cost and request fit

The TUI SHALL provide `/cost` and an estimated context indicator for the relevant active request, alongside existing model, effort, mode and permission state.

#### Scenario: Present usage at the point of interaction
- **WHEN** the terminal displays the session totals or an estimate for a request
- **THEN** It SHALL distinguish actual reported token counts from incomplete components, unknown prices, assumed model windows and subscription API-equivalent estimates; it MUST NOT present an estimate as a bill, remaining subscription quota or known zero.
- **AND** When optional history is omitted for fit, the user SHALL see its actual count without a false claim that persisted history was deleted. Headless output SHALL keep its existing machine format and may expose these facts only through an explicit compatible structured field or command output.

#### Scenario: Partial ledger and assumed window
- **WHEN** `/cost` inspects a resumed pre-ledger session using a model without a verified window or complete price
- **THEN** known usage appears with incomplete history and price labels, and the status identifies the assumed context bound.

#### Scenario: Narrow terminal with concurrent status
- **WHEN** the TUI shows context, cost and permission status in a narrow pane while a request is active
- **THEN** the current selection and operation controls remain usable and no provisional preview or private continuation becomes durable cost text.

### Requirement: Layered managed and local invocation behavior

Kuru SHALL resolve configuration in the order built-in defaults, managed ordinary defaults, existing user file, outer-to-inner ancestor project files, saved mode/model/effort preferences, discovered project-local file, explicit `--config` file, repeatable `-c` values, and dedicated CLI flags.

#### Scenario: Combine managed and local choices
- **WHEN** Kuru resolves an invocation under the applicable configuration layers
- **THEN** It SHALL enforce managed constraints on memory and other preflight values before activation, then check saved mode/model/effort against their locks after reading those preferences and before provider, tool or prompt dispatch. `kuru config` SHALL inspect the resolved values without opening memory and SHALL redact MCP environment values from every layer.

#### Scenario: Precedence across local and CLI
- **WHEN** a user file, project file, untracked project-local file and `-c` each select a different mode
- **THEN** the `-c` mode is effective and an explicit dedicated `--mode` value supersedes it.

#### Scenario: Constraint after saved preference
- **WHEN** a remembered model choice or a CLI override conflicts with managed policy
- **THEN** configuration fails before constructing a configured provider or reading its credentials.

### Requirement: Runtime uses the reviewed instruction projection

The chat harness SHALL receive the immutable composed instruction projection captured and approved for its invocation, including bounded omission notices and excluding resolved import directives and omitted source bodies. It SHALL NOT reread instruction files after construction or reinterpret imports itself.

#### Scenario: Source replacement after capture
- **WHEN** an applicable source is replaced after snapshot capture and before an actor request
- **THEN** that request contains the reviewed captured projection and not bytes from the replacement.

### Requirement: Plain memory-open activity

While a command opens project memory, the application SHALL show one plain sentence naming Kuru's current activity, from a fixed set of five, without a title, label, stage name, jargon, elapsed counter or estimate.

#### Scenario: Open memory outside the full-screen interface
- **WHEN** a command uses the plain progress display to open memory
- **THEN** The five sentences are `Opening this project's memory…`, `Getting Kuru's memory ready on this computer…`, `Creating this project's memory…`, `Upgrading this project's memory…` and `Waiting for another copy of Kuru to finish with this project's memory…`; each SHALL end with U+2026, be defined once as one constant in one module, and appear with no `Memory:` prefix and no ready line.
- **AND** A sentence other than the opening sentence SHALL appear only after an observed stage begins that activity, and SHALL be replaced when a later observed stage begins different work; stages that begin no new activity, and unknown stages, SHALL NOT change it. A wait shorter than one 100 ms tick MAY never be shown.
- **AND** On a terminal the sentence SHALL be rewritten in place, shortened to the terminal width while keeping its trailing ellipsis, measured so that ambiguous-width characters cannot cause wrapping or an incomplete erase, and erased when memory is ready or the open fails; otherwise each new sentence SHALL be written once on its own line, never repeating the previous line, and nothing SHALL be written at ready.
- **AND** The sentence SHALL be written to standard error; it MUST NOT reach machine standard output: it is written to standard output only for an interactive session whose standard error is not a terminal and whose standard output is a terminal, before the interface takes the screen, and `--json` output MUST be unchanged.
- **AND** An output failure SHALL stop further sentences without affecting the open. The notices about leftover engine setup files SHALL follow a successful open on their own line and name the configured cache folder when `memory.cache_dir` is set.

#### Scenario: First launch on a terminal
- **WHEN** interactive Kuru first opens a new project's memory on a terminal
- **THEN** the terminal shows the opening sentence and then the project-creation sentence, and erases the line before the interface starts.

#### Scenario: Headless JSON
- **WHEN** `kuru run --json` first opens a new project with an empty engine cache and a non-terminal standard error
- **THEN** standard output is exactly the parseable result
- **AND** standard error holds the opening sentence first, then the engine-preparation sentence before the project-creation sentence, each of those two once, every line one of the fixed sentences, no line equal to the line before it, and no ready line.

#### Scenario: Reopening
- **WHEN** an existing current project is opened again and no other process holds it
- **THEN** only the opening sentence appears.

#### Scenario: Another process holds the project
- **WHEN** another process holds owner authority without an attachable endpoint
- **THEN** the waiting sentence appears
- **AND** the opening sentence replaces it once that process releases authority and Kuru starts its own owner.

#### Scenario: Upgrade
- **WHEN** an existing project's stored memory is upgraded to this version's format
- **THEN** the upgrade sentence appears, and an upgrade that is part of creating a project keeps the creation sentence.

#### Scenario: Interactive with redirected standard error
- **WHEN** interactive Kuru starts with standard error redirected to a file
- **THEN** the sentence appears on the terminal before the interface, and none is written to that file.

#### Scenario: Narrow terminal
- **WHEN** the terminal is narrower than the current sentence
- **THEN** the sentence is shortened to fit on one line and still ends with an ellipsis.

#### Scenario: Open fails
- **WHEN** the memory open fails on a terminal
- **THEN** the sentence is erased before the error is printed.

### Requirement: Open marker lines

Only when the environment variable `KURU_OPEN_MARKERS` is exactly `1`, the release binary SHALL write to standard error, whether or not standard error is a terminal, one ASCII line per event, flushed after each line and carrying nothing else: `kuru-open-marker v1 <event> <monotonic_ns>`.

#### Scenario: Emit progress markers for a memory open
- **WHEN** the process presents a memory-open stage to the terminal
- **THEN** The events SHALL be `open-start`, before the client's first attach attempt; `waiting-ownership`, once and only when a project-ownership wait happens (is observed), even if a later stage replaces the waiting sentence before it is drawn; and `ready`, where memory becomes ready, including an attach to a running owner, and not on failure.
- **AND** `<monotonic_ns>` SHALL be an unsigned decimal taken from one monotonic clock anchor per process. On a terminal a marker line MUST NOT corrupt the in-place sentence: the sentence is erased, the marker written, and the sentence redrawn. A marker write failure MUST NOT stop sentences or affect the open. With the variable unset, nothing SHALL change.
- **AND** The variable MUST be documented only in the developer documentation.

#### Scenario: Markers off
- **WHEN** `KURU_OPEN_MARKERS` is unset or not `1`
- **THEN** no `kuru-open-marker` byte is written anywhere.

#### Scenario: Markers on, uncontended
- **WHEN** `KURU_OPEN_MARKERS=1` and a command opens a new project with a non-terminal standard error
- **THEN** `open-start` is the first standard error line, `ready` appears once after every sentence, no `waiting-ownership` appears, non-decreasing nanosecond values are used, and standard output is unchanged.

#### Scenario: Markers on a terminal
- **WHEN** `KURU_OPEN_MARKERS=1` and the sentence and markers share a terminal
- **THEN** no marker shares a line with a sentence, and the final visible line after ready is empty.

#### Scenario: Marker while waiting
- **WHEN** a project-ownership wait happens (is observed), even if a later stage replaces the waiting sentence before it is drawn
- **THEN** exactly one `waiting-ownership` marker is written for that open.

### Requirement: Independent exit dream ownership

Normal interactive quit and successful fresh Run SHALL transfer an enabled exit dream to one independently cancellable Kuru worker and return the shell without awaiting inference. Only an admitted worker MAY run it. Kuru MUST restore the terminal, announce the finishing dream and its exact cancel command on stderr, and keep provider work outside the memory service.

#### Scenario: Exact handoff
- **WHEN** a session with completed work quits normally
- **THEN** the worker uses captured project identity, instructions, effective configuration and provider session, holds its own checked memory attachment and exclusive session driver, and takes no terminal, command pipe, extra tool authority or interactive approval.

#### Scenario: Lost ownership
- **WHEN** workspace identity, login, session state or exclusive admission changes before acceptance
- **THEN** the handoff fails closed before dream inference without using a replacement project or driver, reporting success or replaying the completed turn.

#### Scenario: Cancel a finishing dream
- **WHEN** the user runs the announced `kuru cancel-dream ID` command
- **THEN** only that live dream receives cancellation through private local IPC. Completion is acknowledged after cleanup, without signaling a numeric PID. Stale or unrelated identifiers cannot cancel another dream.

#### Scenario: No eligible exit dream
- **WHEN** dreaming is disabled, there is no completed work, the completed answer is reused, or interactive input or rendering fails
- **THEN** foreground cleanup runs without starting an exit dream.

### Requirement: Actor settlement before driver recovery

After a dropped turn or owner loss, the runtime SHALL request cancellation and await actual FIFO worker settlement before recovering a journal, publishing a new session or releasing native exclusion. Elapsed time cannot complete or fail this barrier. Worker loss MUST follow checked failure or recovery handling, without replaying a possibly accepted effect.

#### Scenario: Actor cleanup still pending
- **WHEN** the worker has not settled earlier cancelled work after thirty seconds
- **THEN** the original session remains protected and its replacement waits for settlement.

#### Scenario: Recovery proceeds
- **WHEN** workers acknowledge the barrier
- **THEN** normal hook settlement, memory checks and journal reconciliation continue, preserving any unresolved outcomes.

### Requirement: Inbound A2A turn lifetime

An accepted A2A SendMessage turn SHALL run to completion, cancellation or reported failure without an elapsed-time cap. Loss of a synchronous direct caller MUST cancel only its own turn. An explicitly detached task MUST remain addressable after caller loss. The runtime SHALL keep ownership while accepted work settles, preserve authoritative completed answers and never replay possibly dispatched effects automatically.

#### Scenario: Continued progress
- **WHEN** a turn produces provider events across more than ten minutes of elapsed time
- **THEN** the original caller receives the settled answer under its request ID

#### Scenario: Caller disconnects
- **WHEN** an admitted synchronous direct caller disconnects before its answer
- **THEN** its cancellation reaches the controlled turn and cleanup runs once before another turn can use the harness

#### Scenario: Cancellation before admission
- **WHEN** a request is cancelled while another turn owns the harness
- **THEN** it never dispatches and it leaves the active turn untouched

#### Scenario: Ingress shutdown
- **WHEN** a running service receives its first Unix interrupt, termination or hangup, or Windows interrupt or break
- **THEN** it closes admission and refuses queued and incomplete requests without cancelling accepted work
- **AND** an accepted turn can finish and return its authoritative result before the harness closes

#### Scenario: A second signal arrives while work is draining
- **WHEN** a second supported signal reaches the service before an accepted turn finishes
- **THEN** Kuru signals that turn to cancel, waits for settlement and preserves any already committed answer
- **AND** on both shutdown paths Kuru awaits cleanup before releasing the session and exiting.

#### Scenario: Detached task still running

- **WHEN** an admitted caller requests an immediate task and leaves before settlement
- **THEN** the service retains that task through ordinary shutdown and accepts a second signal to cancel it before releasing ownership.

### Requirement: Transcript roles survive display name collisions

The terminal SHALL use the origin of a message to distinguish a peer reply, the person's message and a runtime notice through live display, relabeling and page installation. A peer name MUST NOT select the person's label or notice behavior.

#### Scenario: Historic part named user
- **WHEN** a saved reply belongs to an existing part named `user`
- **THEN** the transcript preserves its peer presentation and only the person's message is shown as `you`.

### Requirement: Rendered peer pool inspection

The terminal SHALL show an interactive overlay of active and archived parts with role, identity, current activity and last modeled state. A relationship view MUST show kind, members, availability, its recorded activity, its own paged history and notes. Inspection MUST preserve drafts and the conversation, keep private bodies and raw records out of the display and release focus on Escape. Ctrl+P SHALL open inspection from an idle draft.

#### Scenario: Move between the pool and a relationship

- **WHEN** someone opens the panel from an idle draft, selects a relationship, reads activity then pages history and notes
- **THEN** the selected identity and omissions stay visible, the narrow screen uses the available area and Escape returns to the same draft.

#### Scenario: Read an archived peer or an incomplete history

- **WHEN** the selected part is archived, lacks a report or the selected relationship has no recorded formation
- **THEN** the terminal clearly identifies the missing or inactive state without estimating history.

#### Scenario: A page cannot be read

- **WHEN** an identity is unavailable or an older page is refused
- **THEN** the overlay shows an explicit read failure, exposes no raw error and does not imply that the retained history ended.

### Requirement: Inspectable and reversible part choices

Existing model and effort commands and pickers SHALL support a single part between turns. Kuru MUST show the effective pair and source, remember changes by stable ID, clear a personal pair and preserve the current turn's snapshot. Only a known model with a nonempty advertised effort list can contradict a proposed effort. Opening a session SHALL report catalog conflicts without preventing access.

#### Scenario: Pick, relaunch and clear
- **WHEN** the person selects a model and effort for one part, relaunches the terminal, clears the choice and launches again
- **THEN** the selected and inherited states both persist and reveal the effective source.

#### Scenario: Unknown capabilities
- **WHEN** a model or effort is unfamiliar or the provider advertises no efforts
- **THEN** Kuru preserves it as written. An incompatible nonempty list refuses a new effort choice and triggers an advisory on opening a previously saved one.

### Requirement: Actor-specific failures and cost

A provider refusal SHALL identify the part, choice, source and remedy without resending on a different model or provider. Other eligible deliberators can continue. Without an eligible speaking choice, or on speaking failure, the turn SHALL fail with the cause. The terminal MUST show the actor breakdown below `/cost` totals with effective choices, incomplete and unknown labels, and API-equivalent estimates for subscription work.

#### Scenario: A refused model
- **WHEN** a part receives a model or effort refusal
- **THEN** an eligible peer may still speak, including a mode's declared replacement after a required draft failed. No actor is retried on a different model. With no eligible speaker, the failure remains explicit.

#### Scenario: Practical terminal sizes
- **WHEN** a person opens `/cost` in narrow and wide terminals
- **THEN** they can read actor names and selections, tokens, timing and labelled estimates. The session amount agrees with the dock.

### Requirement: Participation evidence for the person

Runtime events SHALL report the participation shape, reason, actors initially asked or skipped and any late join and cause. The terminal SHALL present this evidence without private bodies and show any configured deliberation tier alongside current choices in `/cost`. Exact retry MUST preserve the recorded decision without another provider request.

#### Scenario: An actor joins late
- **WHEN** a skipped actor is later invited through mail or a relationship
- **THEN** the evidence distinguishes its late participation from a request failure and contains no private mail or contribution body.

### Requirement: Independent A2A conversations

The listener SHALL select one checked project session per inbound conversation, return its context identifier and generate a fresh context when none is supplied. It MUST authenticate and validate text input and supported methods before selecting or creating a session. Exact part targets MUST retain ordinary public turn and mode eligibility semantics.

#### Scenario: Explicit conversations and restart

- **WHEN** two conversations send different questions with the same message identifier and the listener restarts
- **THEN** the retained transcripts and replies stay distinct, and an exact retry returns only the original conversation's answer without new inference.

#### Scenario: Implicit conversation

- **WHEN** two calls omit the context identifier
- **THEN** each reply identifies a different conversation and a subsequent message may explicitly continue either one.

#### Scenario: Invalid content and unsupported operations

- **WHEN** a client submits file or data parts, requests push notifications or asks for an extended card
- **THEN** the service returns the A2A content-type, push-unsupported or missing-extended-card error before a session or provider effect.

#### Scenario: Busy or unproven binding

- **WHEN** another process drives the conversation or the catalog or session lacks the checked conversation binding
- **THEN** the listener refuses the turn without dispatching or returning stored material.

#### Scenario: Someone selects the new session first

- **WHEN** the new catalog row changes or runtime state appears between creation and driver selection
- **THEN** the listener refuses the original binding attempt and cannot adopt that state on a later request.

#### Scenario: Local continuation after remote work

- **WHEN** the most recent conversation was started by an A2A client
- **THEN** ordinary continuation selects the latest active local conversation, and explicit local resume of the bound session directs the user to fork a settled public prefix.

### Requirement: Journal-backed A2A tasks

The authenticated listener SHALL support GetTask, ListTasks, CancelTask and immediate task returns after durable admission. It MUST bind each task to the project, client conversation, message and exact root or part endpoint. Only matching ingress turns qualify. Completed output requires an authoritative ended journal. Interrupted or unresolved work MUST retain its status and possible external effects through restart without automatic resend.

#### Scenario: Read and stop while the model is busy

- **WHEN** a caller reads or cancels an admitted task during inference
- **THEN** the call can reach the task independently of the running harness guard and cancellation reports the settled outcome before accepting fresh work.

#### Scenario: An inaccessible task

- **WHEN** a caller requests a local turn, an unknown identity or a different endpoint's task
- **THEN** the service reports task not found. Missing credentials are rejected before any lookup. Cancellation of a terminal task returns task not cancelable.

#### Scenario: Filtered discovery

- **WHEN** matching tasks have identical status times among unrelated project state
- **THEN** newest-first, cursor-based pages retain a stable identity tie-break, correct filtered total and bounded ordered histories from one committed revision per response.

#### Scenario: Restart after final or uncertain work

- **WHEN** the server restarts after completed, cancelled or unconfirmed work
- **THEN** each task exposes only its own authorized public status and result. Unconfirmed dispatch remains explicit and no read restarts a turn.

### Requirement: Public A2A task streams

Root and part endpoints SHALL advertise and serve authenticated A2A 1.0 SendStreamingMessage and SubscribeToTask. Each stream MUST start with the current authorized task and end at settlement with one authoritative result or explicit evidence failure. A public preview MUST remain bounded, provisional and isolated to its own worker. Stream loss MUST leave admitted work addressable without resending.

#### Scenario: A caller reconnects while the task runs

- **WHEN** an authenticated caller disconnects and subscribes through the original endpoint during a turn
- **THEN** the current task precedes any new updates, the provider runs once and the settled journal determines the final result.

#### Scenario: A later caller reuses a message ID

- **WHEN** different conversations reuse one message ID while an earlier stream remains unread
- **THEN** each sees only its own public text and settlement. No reasoning summaries, deliberation, activity or another conversation's tail are exposed.

#### Scenario: Subscription is unavailable

- **WHEN** the caller lacks credentials or requests a foreign, unknown or terminal task
- **THEN** authentication precedes lookup, an inaccessible task returns task not found and a terminal one returns unsupported operation.

#### Scenario: Shutdown while subscribed

- **WHEN** the first signal starts draining and a second can still cancel accepted work
- **THEN** either completion or cancellation closes each attached stream after settlement without waiting for another turn or client disconnect.

### Requirement: Human-only MCP progress

The runtime SHALL publish only bounded progress for the matching pending tool to the operator's activity view. The preview MUST remain independent of provider requests, tool observations, durable histories and final results. A slow terminal MUST NOT block protocol service.

#### Scenario: Observe work before settlement

- **WHEN** an interactive tool reports progress and then finishes
- **THEN** its pending card shows the progress, the terminal receives its settled outcome, and no progress or completion from another call changes that card.

#### Scenario: Same model-visible result

- **WHEN** a tool gives the same final result with or without progress notifications
- **THEN** the next model request receives the same settled tool content and no progress metadata or notification text.

### Requirement: Submit selected MCP content from a local draft

Kuru SHALL fetch selected resources or a named prompt only on deliberate local submission. A successful fetch supplies bounded, redacted, alias-attributed untrusted text to one ordinary user turn. The original draft remains the composer history entry. An error, cancelled request or withdrawn draft SHALL start no such turn.

#### Scenario: Select a prompt

- **WHEN** a person runs `/mcp prompt ALIAS NAME` with optional JSON string arguments
- **THEN** the checked name and arguments reach that alias under foreground permissions
- **AND** the visible text is ordinary user content regardless of roles supplied by the server

#### Scenario: Refer to a resource

- **WHEN** a person submits a draft containing `[[mcp:ALIAS:URI]]`
- **THEN** each distinct selected resource is checked and its filtered text is attributed alongside that message
- **AND** no portion of a failed or oversized set starts a turn

#### Scenario: Boundaries of local submission

- **WHEN** a marker is escaped, quoted as code, generated by a command, returned by a server or submitted through an attached relay
- **THEN** it does not trigger a fetch or any further command processing
- **AND** a paste does not execute a selection automatically, including returns delivered as Windows console key events

#### Scenario: Retire a prepared draft

- **WHEN** the user cancels, edits or withdraws the submission or leaves the originating session before admission
- **THEN** no prepared content carries over to a subsequent submission

### Requirement: Confirm human responses privately

The original terminal SHALL identify the server asking for input and let the person edit and confirm a form, decline it or dismiss it. No response grants permissions. Kuru MUST display the complete target URL before accepting link consent, use the desktop handoff only on explicit agreement and keep question responses out of history, ordinary events and control clients.

#### Scenario: Edit before sharing

- **WHEN** a person types an answer, changes it and explicitly confirms the displayed response
- **THEN** only the confirmed valid fields reach the requesting server, with no default answer, echoed private response or change to the underlying draft.

#### Scenario: Decline or dismiss

- **WHEN** the person declines, dismisses or cancels a pending interaction
- **THEN** Kuru shares no answer or authorization, and the approved call either receives the corresponding action or settles through existing cancellation.

#### Scenario: See the destination

- **WHEN** a link arrives in an active call
- **THEN** Kuru shows the alias, host and full URL without prefetching, and an incomplete frame, paste, dismissal or detached terminal cannot authorize navigation.

### Requirement: Review MCP questions before turn admission

A local person preparing an explicitly selected MCP prompt or resource SHALL have the same private form and link review as during a tool exchange. A permission decision MUST remain distinct from the question. Prepared content SHALL enter a turn only on successful completion under the originating draft.

#### Scenario: Complete one local selection

- **WHEN** the selected server asks the local person for a field and the person confirms it
- **THEN** only the checked final input is eligible for the turn, with no question response or request state in draft history or provider messages.

#### Scenario: Cancel before preparation

- **WHEN** the user dismisses a question or the terminal disconnects during review
- **THEN** the selection supplies no turn and no outstanding question remains available on another submission.

### Requirement: Persist a single choice at the workspace root

The shell command `kuru config set` SHALL write a mode, model or effort to the exact workspace's project-local file by default or the project file on explicit request.

#### Scenario: Save a validated setting

- **WHEN** the person saves a choice from the CLI
- **THEN** It MUST check the requested choice and merged configuration against managed policy and mode constraints before publication.
- **AND** It MUST preserve unrelated bytes, including comments and other layers' absence, and accept unfamiliar provider choice names.
- **AND** It SHALL report the file and any higher layer, including the possibility of a remembered choice when writing the project layer.

#### Scenario: Save without activating authority

- **WHEN** the user saves a model on a project with configured tools and an existing approval
- **THEN** the command changes only the requested setting, preserves the approval, and opens no memory, provider or tool.

#### Scenario: Refuse unsafe publication

- **WHEN** a target is tracked project-local configuration, unsafe, oversized or concurrently changed, or the value conflicts with management or a mode invariant
- **THEN** the command refuses before publishing and preserves existing bytes. A failure after replacement reports uncertain publication separately.

#### Scenario: New private choice

- **WHEN** a new project-local file is not already ignored by Git
- **THEN** Kuru adds a path-specific private exclude rule for that worktree or reports the failure while keeping the file. Tracked ignore files and global settings remain untouched.

### Requirement: Check the exit dream recipient

The independent exit dream SHALL recheck the captured provider destination against the actual project and attached store before any provider dispatch. A background process MUST NOT establish an initial destination, grant approval or substitute another provider.

#### Scenario: The approved route remains in place
- **WHEN** the independent worker reacquires the unchanged session and recognizes its destination
- **THEN** the worker can finish consolidation using the captured configuration.

#### Scenario: Missing approval
- **WHEN** the same worker cannot prove destination recognition
- **THEN** it closes its session admission without sending project context.

### Requirement: Review and inspect a configured actor destination

Kuru MUST request a local sharing decision before contacting a previously unconfirmed assigned destination with project work. The decision SHALL bind the current project store to the exact recipient and be reusable for the same recipient across sessions. The terminal SHALL show effective provider and source and distinguish file assignments from changes to remembered Codex choices.

#### Scenario: Withhold or confirm
- **WHEN** an actor first needs a new destination
- **THEN** no, cancellation or an unavailable reviewer leaves that destination untouched and sends no request elsewhere on that actor's behalf
- **AND** an affirmative local answer permits that destination and avoids a second review after restart or resume

#### Scenario: Inspect selections and usage
- **WHEN** the person inspects part choices or the cost report
- **THEN** the current assignment and its source can be distinguished from the provider that handled earlier requests
- **AND** a Codex model change cannot silently modify another provider's settings

### Requirement: Review and display provider changes

The local foreground terminal SHALL require the same project destination decision for a provider reached by fallback as for direct selection. The conversation MUST show one notice per move, naming the actor, rejected and replacement entries and rejection category. The notice MUST NOT become actor input.

#### Scenario: The person declines
- **WHEN** a chain reaches a new destination and the person declines, cancels or loses the review
- **THEN** the service receives no request and this chain stops without bypassing it

#### Scenario: The person accepts
- **WHEN** the person confirms that destination and retained memory has the same project identity
- **THEN** the next admitted move may proceed after one visible notice
- **AND** subsequent use in a resumed or new session reuses the same confirmation without a new prompt

# terminal-accessibility Specification

## Purpose
Keep interactive controls discoverable and usable across terminals and input methods. People can find the actions available on each screen, decide what to authorize and interrupt active work.

## Requirements

### Requirement: Discoverable terminal actions

The interactive terminal SHALL give keyboard actions names and resolve them in their active context. `/help keys` SHALL show the current bindings from that same catalog. Ctrl+C SHALL remain available to cancel a running operation or quit. A key binding SHALL never execute arbitrary text, supply a permission by itself or turn a paste, mouse event, key release or terminal reply into a prompt answer.

#### Scenario: Find the right action

- **WHEN** a person enters `/help keys`
- **THEN** the terminal shows the shortcuts by context, with alternative keys and the source of the bindings
- **AND** reading this local help requires no provider request and changes no project preference

#### Scenario: Enter or leave a context

- **WHEN** the same physical gesture means different things during editing and in a picker or modal review
- **THEN** only the active action is delivered and the existing checks on that action still run
- **AND** leaving a screen restores normal editing and navigation

#### Scenario: Interrupted input

- **WHEN** a permission, instruction review, question or attachment panel owns input
- **THEN** Ctrl+C retains priority and cancelling or dismissing a decision authorizes nothing
- **AND** a draft paste and a terminal background response are never interpreted as affirmative shortcuts

### Requirement: Personal terminal bindings follow their displayed choices

Kuru SHALL load personal keyboard shortcuts once per interactive invocation and apply the same active bindings to dispatch, on-screen hints and help. The source MUST be the person's Kuru configuration directory. Ctrl+C MUST remain available. Permission and instruction answers MUST require a displayed choice.

#### Scenario: A user chooses a different keyboard

- **WHEN** a valid personal `keybindings.toml` remaps composer, navigation and prompt actions
- **THEN** interactive startup applies the named replacements, keeps unmentioned actions and displays the source and active alternatives
- **AND** a project, explicit configuration file or session switch cannot change the bindings

#### Scenario: A supplied entry is unusable

- **WHEN** a file contains an unknown action, invalid chord, active conflict, Ctrl+C reassignment or empty answer
- **THEN** startup reports the file and entry before taking over the terminal
- **AND** invalid interactive bindings do not change command-line operations

#### Scenario: Permission follows displayed input

- **WHEN** the question's choices have changed or no longer fit
- **THEN** only a visible active answer can grant access
- **AND** remapped former answers, release events, repeats and pasted words cannot grant permission

#### Scenario: Open the personal binding file

- **WHEN** the person requests `/keybindings` while idle
- **THEN** Kuru writes defaults only when absent and opens the checked file in the configured editor
- **AND** on return it restores terminal input and explains when the new keys will take effect

### Requirement: Linear terminal conversation

The opted-in interactive terminal SHALL present newly settled speech, activity, decisions, public tool results, limits and notices once in reading order. It MUST use ordinary scrollback, work without cursor addressing and retain the user's editable draft. It MUST avoid screen takeover, colors, portraits, animation, repeated status and changes to permission, memory or transcript semantics.

#### Scenario: Input and output share a terminal

- **WHEN** a turn runs with several speakers and a tool while the person types a new draft
- **THEN** Kuru identifies work, projected tool results, speakers, visible progress, answers and limits in order
- **AND** waiting alone produces no output and the next submission retains the draft
- **AND** the terminal recovers its original modes on exit, startup failure, handoff or interruption

#### Scenario: Transient summary boundaries

- **WHEN** speaking requests finish faster than the regular display refresh
- **THEN** the selected speaker's bounded visible streaming summary tail can appear once per request
- **AND** private reasoning records, raw provider coordinates, other actors' histories and withheld arguments stay absent
- **AND** a slow or unavailable display never blocks a request producer

#### Scenario: Signal only on focus loss

- **WHEN** a turn finishes or a decision is needed
- **THEN** the text appears regardless of focus
- **AND** only a known unfocused terminal may signal, once per event and never for replay or silence

### Requirement: Plain terminal decisions

The linear presentation SHALL offer numbered decisions and choices through existing actions, with numbers entered as text and confirmed by Enter. Keybindings MUST apply to editing and cancellation without changing those numbers. Ctrl+C MUST interrupt a running turn or quit. No input may approve an unseen scope or take authority through another path.

#### Scenario: Pending requests

- **WHEN** a permission, nested instruction or question requires a response
- **THEN** the active request and choices are printed before dispatch
- **AND** a number plus Enter can answer only a displayed available option for that request
- **AND** a remapped full-screen answer cannot change those numbers, and cancel approves nothing

#### Scenario: Local and session choices

- **WHEN** the user changes a session, model, effort or framework, inspects details or chooses a local action
- **THEN** numbered choices use the same active state and permissions as the full-screen controls
- **AND** private review inputs stay outside the ordinary transcript and recall

### Requirement: Choose a displayed approval with the mouse

With mouse capture enabled, an interactive tool permission or workspace instruction review SHALL accept a primary press and release on the same enabled choice of the same request. Choices MUST come from the completed review layout and dispatch the displayed decision directly without synthesizing a key. The same limits on remembering a grant or approving a complete manifest SHALL apply to keyboard and pointer answers.

#### Scenario: Choose once or deny

- **WHEN** the user presses and releases on one visible option in the current compact or wrapped prompt
- **THEN** the existing decision channel receives that option once. Remapped shortcut labels retain their action, and the draft remains intact.

#### Scenario: Interrupt or replace a review

- **WHEN** the request changes, the terminal resizes or loses focus, the user drags, releases on a different choice, disables capture or supplies another input before release
- **THEN** the partial gesture cannot answer a request, even if a new choice looks identical.

#### Scenario: No available choice

- **WHEN** the user clicks prompt text, disabled persistence, decoration, an incomplete review or a plain terminal
- **THEN** the pointer does not answer the request.

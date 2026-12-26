# Spec Delta

## ADDED Requirements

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

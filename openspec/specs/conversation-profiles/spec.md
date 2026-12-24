# conversation-profiles Specification

## Purpose
People choose how Kuru's peers hold a conversation and whether to enter a
guided exercise. The session records those choices while the runtime
preserves equal standing, private histories and a visible way to leave.

## Requirements

### Requirement: Chosen conversation instructions

Kuru SHALL ship only `default` with the existing shared instructions byte for byte. A different selection SHALL affect the next turn's shared register alone. The session SHALL retain its choice, and a new session in the project SHALL start with the most recent recorded choice. A successful change SHALL publish a typed event after persistence. Tool grants, recipients, visibility, equal standing and role text SHALL remain independent of that selection.

#### Scenario: Change between turns

- **WHEN** the person selects a written profile and later resumes the session
- **THEN** each ordinary actor request uses the selected text, the common prefix stays shared, and writing a tool claim grants no permission.

#### Scenario: Missing or changed selection

- **WHEN** saved profile instructions cannot be matched to reviewed content
- **THEN** further inference with those instructions is refused and the person can choose another profile or reset to `default`.

### Requirement: Exercising by choice

Only an explicit person command SHALL start a declared exercise. The runtime SHALL persist its opt-in, session scope, current step and terminal state. One step at a time SHALL govern each completed turn. The runtime SHALL end the exercise at completion, its declared bound, a mode change or a requested exit. No time limit, automatic restart, prompt or model reply SHALL decide that lifetime.

#### Scenario: Resume, retry and change register

- **WHEN** a participant resumes an active step, changes profile or replays a completed turn
- **THEN** the cursor is retained, only a fresh completed turn advances it, and typed events identify progress and the end reason.

#### Scenario: Scope exhausted

- **WHEN** a model asks to continue after the allowed work
- **THEN** the recorded exercise stops and later requests contain no step instructions.

### Requirement: Visible exit

The terminal SHALL display the active profile and any running exercise with `/exercise exit` and its key. The key SHALL work through overlays and while busy. A mid-turn exit SHALL use typed cancellation and wait for settlement before recording the end. Exit SHALL preserve transcript, retained notes, draft and existing focus.

#### Scenario: Stop during inference

- **WHEN** the person uses the exit key with a provider request in flight
- **THEN** the request stops, the turn settles through the journal, and the end event identifies the reached step.

#### Scenario: Stop between turns

- **WHEN** the person leaves an exercise with the command
- **THEN** the visible indicator clears only after the choice is stored and remains clear on resume.

### Requirement: Visible internal work under human control

The terminal SHALL identify a running mode procedure and its current step and offer a stop during or between turns. A personal exercise SHALL take precedence and remain subject to explicit opt-in. Stopping internal work SHALL preserve the draft, conversation and existing exercise controls.

#### Scenario: Stop a mode procedure

- **WHEN** the person stops a procedure during an active provider request
- **THEN** the terminal cancels through the ordinary turn path, waits for settlement and records a stop in the original scope.

#### Scenario: Choose an exercise

- **WHEN** the person opts into a guided exercise while an internal procedure is available
- **THEN** their exercise owns the visible exit and the internal cursor waits until the exercise ends.

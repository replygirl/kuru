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

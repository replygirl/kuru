## ADDED Requirements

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

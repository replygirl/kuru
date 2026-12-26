## ADDED Requirements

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

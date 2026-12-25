# Spec Delta

## ADDED Requirements

### Requirement: Exact typed characters on Windows

On Windows, Kuru SHALL insert a printable character that the console carries on the release of the Alt key, and insert it exactly once. The classic console sends punctuation and accents missing from the keyboard layout this way. Any other key release MUST NOT insert a character or run a command.

#### Scenario: Type or paste punctuation missing from the layout
- **WHEN** the console delivers curly quotes, dashes, an ellipsis or a combining accent as Alt codes
- **THEN** the draft and the submitted prompt contain exactly those characters in order

#### Scenario: Release a key that carries a different character
- **WHEN** Shift is released before a letter, or a dead key reports its character only on release
- **THEN** the release inserts nothing

#### Scenario: Use an Alt shortcut
- **WHEN** a user presses and releases an Alt chord such as Alt+B
- **THEN** Kuru runs that shortcut once and inserts nothing

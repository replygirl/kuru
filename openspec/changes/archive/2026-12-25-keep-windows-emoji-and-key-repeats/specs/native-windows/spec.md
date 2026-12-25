# Spec Delta

## MODIFIED Requirements

### Requirement: Exact typed characters on Windows

On Windows, Kuru SHALL insert each character that the console reports as typed exactly once, including one that arrives as an Alt code or as two halves. An ordinary key release MUST NOT insert a character or run a command.

#### Scenario: Type or paste punctuation missing from the layout
- **WHEN** the console delivers curly quotes, dashes, an ellipsis or a combining accent as Alt codes
- **THEN** the draft and the submitted prompt contain exactly those characters in order

#### Scenario: Type an emoji in Windows Terminal or the classic console
- **WHEN** the console delivers an emoji as pressed and released halves, or as Alt codes
- **THEN** the draft and the submitted prompt contain that emoji once

#### Scenario: Release a key that carries a different character
- **WHEN** Shift is released before a letter, or a dead key reports its character only on release
- **THEN** the release inserts nothing

#### Scenario: Use an Alt shortcut
- **WHEN** a user presses and releases an Alt chord such as Alt+B
- **THEN** Kuru runs that shortcut once and inserts nothing

## ADDED Requirements

### Requirement: Held keys act as often as Windows reports

On Windows, a held key MUST act exactly as many times as the console reports, whether each repeat is its own record or several share one record with a count.

#### Scenario: Hold a key down
- **WHEN** the console reports several presses of a held key as one record with a count
- **THEN** Kuru acts that many times, for text, editing keys and shortcuts alike

#### Scenario: A repeat arrives while a press is being read
- **WHEN** the console receives another repeat between Kuru reading the count and removing the record
- **THEN** that repeat is delivered as its own press and is neither lost nor counted twice

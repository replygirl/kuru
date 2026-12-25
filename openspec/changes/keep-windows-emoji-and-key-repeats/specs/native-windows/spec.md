# Spec Delta

## ADDED Requirements

### Requirement: Exact emoji and held keys on Windows

On Windows, Kuru SHALL insert a character that the console sends as two halves exactly once. A held key MUST act as many times as the console reports, and no more.

#### Scenario: Type an emoji in Windows Terminal or the classic console
- **WHEN** the console delivers an emoji as pressed and released halves, or as Alt codes
- **THEN** the draft and the submitted prompt contain that emoji once

#### Scenario: Hold a key down
- **WHEN** the console reports several presses of a held key as one record with a count
- **THEN** Kuru acts that many times, for text, editing keys and shortcuts alike

#### Scenario: A repeat arrives while a press is being read
- **WHEN** the console receives another repeat between Kuru reading the count and removing the record
- **THEN** that repeat is delivered as its own press and is neither lost nor counted twice

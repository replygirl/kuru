# Spec Delta

## ADDED Requirements

### Requirement: Busy terminal command policy

The typed command registry SHALL distinguish immediate local information and quit, commands refused while busy because they change the session or sign-in or open a picker, and commands that wait in input order. Refusal MUST explain the reason and preserve the draft. Custom prompts SHALL be expanded at ordinary dispatch. Model, effort and mode selections with arguments MUST affect only later dispatches.

#### Scenario: Interleaved settings
- **WHEN** a model selection waits between two queued prompts
- **THEN** the first uses the existing selection and the second uses the new selection after it succeeds.

#### Scenario: Busy picker
- **WHEN** the person requests a picker or a session switch during a running turn
- **THEN** no action is queued or dispatched, the input remains editable and the terminal explains how to proceed.

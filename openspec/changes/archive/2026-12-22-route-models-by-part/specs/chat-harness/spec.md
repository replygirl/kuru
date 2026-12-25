# Spec Delta

## ADDED Requirements

### Requirement: Inspectable and reversible part choices

Existing model and effort commands and pickers SHALL support a single part between turns. Kuru MUST show the effective pair and source, remember changes by stable ID, clear a personal pair and preserve the current turn's snapshot. Only a known model with a nonempty advertised effort list can contradict a proposed effort. Opening a session SHALL report catalog conflicts without preventing access.

#### Scenario: Pick, relaunch and clear
- **WHEN** the person selects a model and effort for one part, relaunches the terminal, clears the choice and launches again
- **THEN** the selected and inherited states both persist and reveal the effective source.

#### Scenario: Unknown capabilities
- **WHEN** a model or effort is unfamiliar or the provider advertises no efforts
- **THEN** Kuru preserves it as written. An incompatible nonempty list refuses a new effort choice and triggers an advisory on opening a previously saved one.

### Requirement: Actor-specific failures and cost

A provider refusal SHALL identify the part, choice, source and remedy without resending on a different model or provider. Other eligible deliberators can continue. Without an eligible contribution, or on speaking failure, the turn SHALL fail with the cause. The terminal MUST show the actor breakdown below `/cost` totals with effective choices, incomplete and unknown labels, and API-equivalent estimates for subscription work.

#### Scenario: A refused model
- **WHEN** a part receives a model or effort refusal
- **THEN** an alternate draft may still carry the turn, but a sole or speaking failure remains explicit. No fallback call is made.

#### Scenario: Practical terminal sizes
- **WHEN** a person opens `/cost` in narrow and wide terminals
- **THEN** they can read actor names and selections, tokens, timing and labelled estimates. The session amount agrees with the dock.

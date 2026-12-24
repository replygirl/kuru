# Spec Delta

## ADDED Requirements

### Requirement: Local theme controls

The shared registry SHALL expose `/theme [NAME]` as a local control,
including while working. The picker SHALL list built-in choices and
captured user themes, preview the highlighted choice, apply on acceptance
and restore on dismissal. It MUST preserve the draft, selection, paste
spans, operation and queued inputs, respect pending reviews and managed
constraints and leave configuration files untouched.

#### Scenario: Preview without losing a draft

- **WHEN** the user opens the theme picker over a draft during work and moves the highlight
- **THEN** the terminal recolors. Escape returns the previous theme and Enter keeps the selected one for this invocation without interrupting work.

#### Scenario: Direct selection

- **WHEN** a user submits a known or unknown theme name
- **THEN** the current invocation applies the known choice or reports the unresolved name. Neither operation calls the provider.

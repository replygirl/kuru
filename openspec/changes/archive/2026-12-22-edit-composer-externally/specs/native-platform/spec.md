# Spec Delta

## ADDED Requirements

### Requirement: Attached interactive program

The native platform SHALL give a selected interactive program access to the terminal while keeping interrupt handling and ownership explicit. A caller SHALL be able to restore original modes and input ownership after completion, interruption, nonzero exit or launch failure. A caller MUST stop reading input before handoff and resume only after native restoration. An interrupt inside the program MUST NOT terminate the parent.

#### Scenario: Unix terminal foreground

- **WHEN** the program reads an interactive line or the terminal sends an interrupt
- **THEN** its fresh process group receives terminal input and signals. The parent regains the foreground and restores modes without signalling any reaped identity.

#### Scenario: Windows inherited console

- **WHEN** a console program runs on Windows
- **THEN** explicit inherited standard handles and Job ownership apply. The program can receive interrupts while the parent remains alive and restores console modes.

#### Scenario: Restore a usable screen

- **WHEN** the program returns after editing, failure or interruption
- **THEN** pending program input stays out of the composer. The application re-enters terminal modes, preserves the selected mouse behavior and redraws before accepting further edits.

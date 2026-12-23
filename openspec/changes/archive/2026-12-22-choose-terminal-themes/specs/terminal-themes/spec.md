# Spec Delta

## MODIFIED Requirements

### Requirement: Semantic presentation palettes

The TUI SHALL resolve its current palette from invocation-local configuration.
The existing dark RGB default and light option MUST remain. Named palettes
including high-contrast dark and light SHALL cover all semantic roles with
bounded overrides, explicit reduced-color fallbacks and inherited syntax colors.
Style changes MUST preserve content, controls, operation identity, cursor
geometry, private history and permission decisions.

#### Scenario: Selected theme reaches current presentation

- **WHEN** a valid theme or role override is selected through existing configuration
- **THEN** transcript, tool cards, composer, dialogs, status and scene use that palette while preserving their textual content and geometry.

#### Scenario: Readable roles with limited colors

- **WHEN** a shipped theme is displayed in truecolor, 256 or classic 16 colors
- **THEN** text, accent, warnings, errors, information and code remain distinguishable against their backgrounds. Reduced motion and nonempty NO_COLOR remain effective.

## ADDED Requirements

### Requirement: Nonblocking automatic palette

The interactive auto choice SHALL use dark until a checked light background
report allows it to repaint. A missing report MUST NOT delay startup or
ordinary controls. A terminal reply MUST NOT become draft text, command
input or a review decision. Noninteractive output and color-disabled
terminals MUST NOT send a background query.

#### Scenario: Late light or dark answer

- **WHEN** the first frame is complete and the terminal then reports its background
- **THEN** the automatic palette follows the answer without changing input or overriding a later manual selection.

#### Scenario: No report

- **WHEN** the terminal never responds
- **THEN** input, focus and paste still work and the dark palette stays visible.

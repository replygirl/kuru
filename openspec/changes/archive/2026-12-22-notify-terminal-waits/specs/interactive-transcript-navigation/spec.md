# Spec Delta

## MODIFIED Requirements

### Requirement: Safe owned terminal integration

Session titles SHALL contain only the fixed prefix and sanitized bounded
session metadata. Kuru MUST change the title only after saving its actual
previous value through a supported stack or native Windows API. Mouse,
focus, paste, alternate screen, raw mode and owned titles MUST be restored
or restoration attempted on every exit path. Headless execution MUST
emit neither titles nor terminal signals.

#### Scenario: Unsafe text and cleanup

- **WHEN** session metadata contains control characters or terminal initialization, rendering or execution fails
- **THEN** escapes cannot be injected and the session guard restores all acquired state, including the previous title.

#### Scenario: Unfocused completion

- **WHEN** the current operation successfully completes a new turn while the terminal is unfocused
- **THEN** only the configured fixed signal can be emitted, without prompt, answer, tool, path, actor-private text or raw error content.

#### Scenario: Unsupported title mechanism

- **WHEN** Kuru cannot preserve a known previous title
- **THEN** the title is left alone regardless of the notification preference.

## ADDED Requirements

### Requirement: Focused and unfocused turn signals

An unfocused terminal SHALL receive one configured signal per successful
new turn or newly opened permission or instruction review. Focused or
unreported focus, failures, cancellation, commands, replay, stale results
and redraws MUST stay quiet. The default SHALL combine a bell with fixed
content-free desktop wording only on recognized terminals or a known
forwarding path. Unsupported hosts SHALL receive the bell alone.

#### Scenario: Review followed by completion

- **WHEN** a turn starts waiting for permission or instruction review while unfocused, then finishes after the user refocuses the terminal
- **THEN** one signal accompanies the wait. Redraws and the focused completion remain silent.

#### Scenario: Capability and preference

- **WHEN** a new turn completes after focus loss
- **THEN** the default sends one bell and requests the same desktop wording on supported paths. Bell-only sends one bell and off emits neither. No host helper is required.

#### Scenario: Silent outcomes

- **WHEN** an exact retry replays a stored result, a turn is cancelled or the terminal never reports focus loss
- **THEN** no bell or desktop request is sent.

## MODIFIED Requirements

### Requirement: Declarative equal-peer work

Each flow SHALL expose independent, closed, serializable choices for order, symmetric workspace tool participation, handoff destinations and relative use, worker limits, result routing, speaker contributions and background command result and takeover access. Defaults SHALL permit every built-in part to act under runtime permissions and use peers only. Validation MUST reject standing tool privilege, supervision, invalid worker limits and invalid handoff weights by statement before activation.

#### Scenario: Peer work by default
- **WHEN** a built-in mode uses the default declarations
- **THEN** every active participant has the same opportunity to use permitted workspace tools, can ask an eligible peer for work and receives no worker authority.

#### Scenario: Explicit worker preference
- **WHEN** a mode describes workers only or mixes workers and peers with declared weights
- **THEN** round-trip serialization preserves the choice and the runtime offers only those selected destinations.
- **AND** the handoff ceilings round each positive share up and both destinations draw from the same tool cap, including a cap of one.

#### Scenario: Invalid privilege or routing
- **WHEN** a declaration attempts a standing exclusive tool role, invalid weights, supervisory authority or an unknown field
- **THEN** loading or validation fails and no profile with that authority becomes active.

#### Scenario: Future background work
- **WHEN** a profile declares which other peers may receive background results and which may take over a command
- **THEN** these independent choices retain their values through serialization without activating a command service.

#### Scenario: A limited worker mode

- **WHEN** a declaration permits workers and specifies `work.workers` as positive depth and direct fan-out up to three and four respectively
- **THEN** both limits survive resolution and round-trip serialization
- **AND** a lower bound of zero, a value over the runtime limit or an unexpected field fails preflight at that statement

#### Scenario: Limits without a destination

- **WHEN** a mode specifies limits and still permits only peers
- **THEN** the runtime offers no delegation tool to its parts

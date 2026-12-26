## ADDED Requirements

### Requirement: Enrollment is a local decision for a specific destination

Only explicit review in a local terminal SHALL enable scheduled contact. Consent MUST name a paired sender, project, session, audience, purpose and cadence. The review MUST disclose the current and default limits and offline reply behavior. The application MUST reject a different binding or policy at confirmation. No activation may precede successful registration.

#### Scenario: A person confirms a first plan

- **WHEN** the person approves a plan in an eligible terminal
- **THEN** the selected profile retains its purpose and next due time after a successful registration, and only the personal cap control can raise the limit

#### Scenario: The person declines, the review changes or the user scheduler fails

- **WHEN** confirmation is absent, reviewed facts are stale or registration fails
- **THEN** the plan does not become active and the caller gets a reason without credentials or private prompt text in process arguments

### Requirement: An OS wake-up runs only selected due work

The scheduler SHALL invoke a bounded pass over due work in the selected local profile and exit. Neither an obsolete wake-up key nor an idle profile may launch a turn. A running receiver takes precedence. Otherwise the process SHALL use the same receiver lease, gateway identity, exact permission decisions and public outcome boundary as an open session.

#### Scenario: A wake-up runs twice

- **WHEN** two invocations overlap or a foreground receiver already holds the authority
- **THEN** only the receiver owner may proceed, no second platform connection or driver opens and each pending schedule advances at most once for its due window

#### Scenario: The platform has pending stop requests

- **WHEN** Telegram returns held replies while no gateway is active
- **THEN** the sender honors currently authorized stops without confirming those updates and blocks sending if it cannot inspect the whole backlog

#### Scenario: A user stops the last plan or replaces the installed executable

- **WHEN** the final withdrawal persists or the executable is updated
- **THEN** old jobs cannot restore withdrawn permission, and a valid registration continues to use its selected installation and private profile without storing messages or credentials in the OS task

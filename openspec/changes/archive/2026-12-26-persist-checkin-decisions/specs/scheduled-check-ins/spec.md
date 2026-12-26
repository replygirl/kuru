## ADDED Requirements

### Requirement: Inspect and stop contact under the selected local user

The application SHALL read and change check-in settings only within the selected user's checked private storage. Its CLI MUST show limits and plans, support personal limit changes and expose a bounded history. Both local command surfaces MUST allow immediate withdrawal independently of project or messaging availability.

#### Scenario: Two users share a computer

- **WHEN** a person changes limits and turns off every plan for their current user
- **THEN** the app preserves other users' limits, active plans, history and registrations across restart

#### Scenario: The final plan ends

- **WHEN** the person turns off the last plan from the terminal or CLI and scheduler removal fails
- **THEN** the off decision remains effective and the person can retry cleanup without enabling anything

#### Scenario: An authorized channel sends an off request

- **WHEN** a checked participant replies off in the conversation named by a plan
- **THEN** the receiver applies the current sender and room checks before saving the withdrawal and permits off all only from the person's own pairing

### Requirement: Reconcile dispatch under a single local lease

The application MUST preserve the pending outcome and an immutable private receipt for every completed attempt. Only the dispatch lease holder may recover pending work. Queries MUST preserve recorded failures and uncertainty and exclude private prompt content.

#### Scenario: Lost completion

- **WHEN** a dispatcher exits after consuming its send allowance
- **THEN** the next holder preserves the charge and records the interrupted delivery as uncertain without submitting it again

#### Scenario: Lost cleanup

- **WHEN** a previous process published a completed receipt before losing its cleanup reply
- **THEN** the next holder retires pending state only against the identical receipt and refuses inconsistent history

#### Scenario: A sender is still active

- **WHEN** another process reads the pending status, changes limits or turns off the plan
- **THEN** it cannot start a second attempt or convert the live outcome into an interruption

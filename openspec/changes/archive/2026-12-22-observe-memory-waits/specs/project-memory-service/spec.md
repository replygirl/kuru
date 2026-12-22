# Spec Delta

## MODIFIED Requirements

### Requirement: Idle shutdown and safe recovery

After startup handoff, starter departure or starter silence, the service SHALL begin shutdown as soon as the last attachment has released and every accepted operation has settled, with no idle window. Shutdown SHALL stop accepting and retire its endpoint, close pools, await its owned supervisor and Dolt reap, and release leases in that order.

#### Scenario: Awaiting the starter
- **WHEN** another client attaches and detaches before the client that started the service
- **THEN** the service remains available until authenticated handoff, starter pipe closure or the startup silence bound. Losing the starter never revokes another attachment or unsettled work.

#### Scenario: Explicit maintenance
- **WHEN** explicit maintenance retains the starter election gate
- **THEN** it may ask an owner with no other attachment to retire.

#### Scenario: Sequential completed commands
- **WHEN** a client arrives as the previous command finishes
- **THEN** it may attach to the still-live generation or wait for complete owned shutdown and start or attach to a successor within its startup budget. Meeting a retiring owner alone MUST NOT produce an error.

#### Scenario: Active client crosses idle interval
- **WHEN** a checked client remains attached beyond the legacy configured idle duration
- **THEN** the owner stays available and no idle deadline terminates its accepted work.

#### Scenario: Accepted work outlives its client
- **WHEN** the last client leaves with an accepted request pending
- **THEN** the owner and engine stay available through settlement and start shutdown immediately afterwards.

#### Scenario: Recovery after a crash
- **WHEN** a successor recovers after a crash
- **THEN** it SHALL use the existing lifecycle locks and uncertain-operation reconciliation before further mutation and SHALL never infer authority to kill a process from a stale PID or occupied port.

#### Scenario: Abandoned client
- **WHEN** a client crashes without explicit detach while another remains attached
- **THEN** the service reclaims only that client's attachment and remains usable for the other client.

#### Scenario: Candidate survives a lost attachment
- **WHEN** an attachment holding a candidate disconnects after an accepted candidate write but before explicit promotion or abandonment
- **THEN** the service releases the connection-owned handle without abandoning or deleting the candidate ref, leaving its branch and rows for exact-ref inspection and later explicit resolution.

#### Scenario: Dream publication follows the exact candidate outcome
- **WHEN** a dream candidate write or promotion loses its reply, including after the owner is replaced or a sibling advances live memory
- **THEN** the runtime retains the candidate and staged report, recovers the exact unit receipt and checked candidate handle before further candidate work, and publishes staged topology only from the exact promoted revision; an open or conflicted ref remains available for explicit resolution without automatic abandonment or replay.

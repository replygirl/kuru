## ADDED Requirements

### Requirement: Independent access to an acting part's background work

The runtime SHALL bind each job to its initiating part, session and mode. Every operation MUST enforce current eligibility. Access to output by another active part and taking over control SHALL independently require the mode's corresponding grant. A current shell denial MUST prevent all further part reads of the job.

#### Scenario: Handoff by an eligible peer

- **WHEN** a peer receives a valid handle and the mode grants background results and takeover
- **THEN** that peer can read new output and stop the command within its own permissions and turn budget, without receiving the initiator's private history

#### Scenario: Peer without both grants

- **WHEN** the mode withholds results, takeover or both
- **THEN** the peer cannot exercise a withheld action, including reading output through a stop reply

#### Scenario: Shell denied during execution

- **WHEN** shell authority is denied after a start
- **THEN** no part, including the initiator, can retrieve further output, and the person and runtime remain able to stop the job

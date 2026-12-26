## ADDED Requirements

### Requirement: Live MCP notification handling

Kuru SHALL consume stdio notifications during and between operations and Streamable HTTP notifications as response events arrive. Notifications MUST NOT accumulate in an unconsumed connection queue. A tool call SHALL request progress with a distinct token. Only increasing progress for that active token can advance its preview. Existing ownership, cancellation, loss-of-progress and sampling-refusal boundaries MUST remain intact.

#### Scenario: A noisy connection stays usable

- **WHEN** a peer sends more notifications than the former queue capacity across one connection and asks for sampling
- **THEN** the client consumes or discards each notification, refuses sampling, and finishes the next valid operation without borrowing another alias's authority.

#### Scenario: Only matching work advances

- **WHEN** progress with old, unrelated or repeated tokens or values arrives alongside increasing progress for the current tool
- **THEN** only current increasing updates advance its preview. Continuing progress can outlive an idle interval and a silent peer still times out without replaying the tool.

# Spec Delta

## MODIFIED Requirements

### Requirement: Semantic event contract and compatible wire adapter

The runtime SHALL use a public semantic `Event` enum as the event type held by
the harness broadcast, trace, completed `TurnOutput`, and TUI callback paths.
Before an event enters any of those paths, one projection boundary SHALL redact
and bound its actor and every payload field. The public adapter SHALL serialize
every event as exactly `kind`, `actor`, and `detail`, preserving the existing
known kind names. Speaker selection SHALL keep a plain reason when activation
is absent and encode the reason and numeric activation together in the same
detail string when present. The adapter MUST read prior plain reasons and
withhold malformed structured selections. Other detail forms SHALL remain
compatible, including `tool-observation` for settled tool observations. New known events SHALL NOT use the legacy escape variant.

#### Scenario: projected semantic event reaches all consumers
- **WHEN** the runtime emits a peer, relationship, state, speaker, or response event containing a projected payload
- **THEN** broadcast, trace, completed output, journal, and TUI receive the matching semantic variant and wire serialization contains only the compatible three keys

#### Scenario: unsafe event material is withheld
- **WHEN** projection of an event actor, kind, or payload fails or exceeds its bound
- **THEN** every public event path contains only the fixed withheld marker and no unprojected material

#### Scenario: Selection carries numeric evidence

- **WHEN** an actor wins on a current reported zero and the trace is serialized and replayed
- **THEN** the same three fields carry both the reason and a real zero inside the selection detail. Older records without activation still decode.

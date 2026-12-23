# Spec Delta

## MODIFIED Requirements

### Requirement: Bounded typed storage requests

The owner SHALL expose only enumerated storage operations over bounded request and response frames. Each response SHALL match the request ID and service generation. A broken or uncertain write response SHALL invalidate its attachment and SHALL NOT trigger automatic replay. Accepted mutations SHALL use the existing store's short serialization and durable receipt reconciliation.

#### Scenario: Concurrent typed writes
- **WHEN** two authenticated clients append typed messages concurrently
- **THEN** both committed messages remain readable from one owner without a general SQL execution endpoint

#### Scenario: Advancing authenticated transfer
- **WHEN** a client and owner exchange a bounded operation frame in several reads or writes
- **THEN** transferring bytes keeps the frame alive. The size check precedes allocation and memory admission remains bounded. Silence, closed peers and invalid messages cannot dispatch incomplete requests or prove an uncertain write.

#### Scenario: An untrusted peer delays authentication
- **WHEN** a connection provides only part of a private handshake proof
- **THEN** partial proof grants no authority or additional authentication interval. A cancelled writable exchange can retain its old connection while a replacement authenticates to the same owner.

#### Scenario: Advancing managed storage operation
- **WHEN** an authenticated typed operation completes several SQL steps, including steps in its owned write worker
- **THEN** the owner may send coalesced increasing counts for that request and generation. No other task, unchanged poll or elapsed interval can advance the count. The client may wait across repeated intervals and still needs a final result or existing receipt proof.

#### Scenario: Service cannot interpret operation progress
- **WHEN** a client and owner differ on support for progress outside the public history calls
- **THEN** the private protocol rejects the mismatch before any operation can dispatch

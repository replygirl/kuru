# Spec Delta

## MODIFIED Requirements

### Requirement: Consistent snapshot preserves original files

Inventory and explicit import MUST open legacy SQLite read-only and preserve the original database and committed WAL bytes. Snapshots MUST include committed WAL data. SQLite may rebuild shared-memory coordination files, so Kuru MUST NOT promise to preserve their bytes. Inventory, exact source proof and snapshot copy MUST refuse a full stall interval and allow longer total work while observed progress continues.

#### Scenario: Snapshot includes WAL and retains originals
- **WHEN** a committed transaction remains in the legacy WAL during inventory or import
- **THEN** the consistent snapshot includes that transaction while the original database and WAL bytes remain unchanged; any SHM rebuild is disclosed accurately.

#### Scenario: Long validated source read
- **WHEN** inventory returns rows or SQLite advances its scan on a validated source for more than thirty seconds overall
- **THEN** the read can complete within existing row, scope and name limits and exact source proof can still stop at its first matching row.

#### Scenario: Stalled source read
- **WHEN** SQLite makes no observed progress for a full stall interval during inventory or exact source proof
- **THEN** the read refuses without a partial inventory or target activation and preserves source and WAL bytes.

#### Scenario: Generated source rows
- **WHEN** a source substitutes a view or virtual table for either ordinary legacy table
- **THEN** inventory and exact source proof refuse before scanning the generated rows.

#### Scenario: Long progressing backup
- **WHEN** a large snapshot continues making progress beyond thirty seconds overall
- **THEN** the copy continues; only a full no-progress interval may trigger the bounded stall refusal.

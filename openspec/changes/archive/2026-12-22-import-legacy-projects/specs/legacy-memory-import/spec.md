## MODIFIED Requirements

### Requirement: Explicit source-selected legacy import

Without `--all-projects`, `kuru memory import` SHALL select exactly one canonical destination project. It MAY default to the exact matching source scope; importing a different scope MUST require an explicit source selection from inventory and MUST record the source-to-target mapping in the durable activation receipt. Import MUST transform only the leading project scope of validated message namespaces and state keys, preserving order, content, and admitted state JSON exactly. For moved-project imports, an unrecognized state-key family, identity-bearing payload, transformed-key collision, row extending the source scope without its separator, or unproved source scope MUST refuse before activation. Same-scope import MUST retain existing compatibility. Automatic first-open import MUST continue skipping rows outside the exact canonical scope.

Import MUST use the existing checked snapshot and schema activation path, retain the original source and a consistent committed snapshot, refuse active destinations and explicit purge suppression, and return only bounded result metadata (source scope, target scope, counts and activated revision), not private rows. A definite no-effect refusal MUST carry a typed refusal kind and MUST leave no new snapshot or candidate in `memory/legacy`.

#### Scenario: Exact-scope import succeeds
- **WHEN** the selected source scope equals the canonical destination, the source is valid, and the destination is absent
- **THEN** only that scope's validated rows are activated once in original order, opaque content is preserved, and the receipt identifies the source, destination, snapshot, and revision.

#### Scenario: Explicit moved-scope import succeeds
- **WHEN** the user explicitly selects one inventoried source scope for a different canonical destination
- **THEN** only the defined leading scope is remapped, admitted JSON and transcript content remain byte-identical, and both scopes are retained in the receipt.

#### Scenario: Ambiguous remapping refuses
- **WHEN** a foreign scope was not explicitly selected or its rows cannot be proven safe to remap
- **THEN** import refuses before activation and does not relabel or copy another project's state.

#### Scenario: Collision, suppression, or active target refuses
- **WHEN** the target already contains memory, is explicitly suppressed, has a transformed-key collision, or has ambiguous retained import state
- **THEN** import reports a typed no-effect refusal and preserves the target, source, snapshots, and suppression state.

## ADDED Requirements

### Requirement: All-project legacy import

`kuru memory import --all-projects` SHALL require a complete bounded inventory before activating any project. It MUST use user-level memory settings under managed policy, bypass workspace discovery and reject simultaneous source remapping. It SHALL import only eligible scopes, each into its matching identity through independent checked admission, validation and receipt publication.

#### Scenario: Mixed inventory
- **WHEN** eligible, active, suppressed and unresolved scopes occur together
- **THEN** the command reports each scope and the unresolved row count, imports each eligible project independently, and preserves every existing project, suppression, retained snapshot and original source.

#### Scenario: Inventory fails
- **WHEN** the source is invalid or exceeds an inventory bound
- **THEN** the command refuses before importing any scope and never returns a partial inventory.

#### Scenario: One scope refuses or the person interrupts
- **WHEN** a scope refuses or cancellation arrives during an owned import
- **THEN** a refusal permits other eligible scopes to proceed, while interruption awaits settlement and marks pending scopes as unattempted. Repeating the command skips active projects and finishes the remainder.

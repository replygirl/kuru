# Design

## Context

Built-in labels live in a 16-character session field and in existing namespace paths. ModeDeclaration already materializes the six policies and records silence. The memory owner checks and reloads the roster before a turn. A separate loader per UI would miss resume, undo and offline paths.

## Goals / Non-Goals

Use one invocation snapshot for discovery, listing and activation. Keep all built-in bytes stable and ordinary offline reads possible without files. No hot reload, migration of old identities, arbitrary code, budget decisions or grant vocabulary in a definition.

## Decisions

Use checked compact identifiers and an explicit authored spelling that fits the existing catalog. Derive part identities from both identifiers, without file names, display labels, order or role. A name-derived seed would replace memory on a spelling fix.

Accept one bounded TOML document per file. Lower the roster and policy statements to the existing declaration including claims, per-part overrides and explicit absences. Reuse its canonical serializer, refusal diagnostics and safety wrapper. A second policy interpreter could admit invalid interactions or drift from the built-ins.

Capture definitions once under existing checked directories. Carry a cheap shared immutable catalog with the effective invocation configuration. Select by exact identity. Resolving per request or with process-global caches would let another project or a later edit change the active instructions.

Retain previous file membership and definition evidence with the existing managed roster. Reconcile in the owner under its normal checked update. Distinguish dream changes from file changes, preserve archived identities and recheck compatibility on reload. Replacing all parts from disk on startup would resurrect retired parts or discard learned ones.

## Risks / Trade-offs

An unreadable file can lose its identifier. Keep its source diagnostic and show previously stored identities separately. Duplicate identifiers with different definitions stay unavailable. An edited definition can invalidate an existing session, so report the need to reopen before dispatch.

## Integration contract

Configuration owns the two roots, reviewed file bytes and origin. The file supplies instructions and typed policy values only. The memory owner persists validated identity and roster facts, never reads a caller's files or activates prompts. Tests use isolated roots, scripted providers, actual storage, a process restart and terminal frames.

## Operational surface

No new listener or background service is involved. Use the configured user directory and the exact reviewed project's .kuru/modes directory. The prompt authority of project files must be approved before use. Users can repair the file or choose another mode while keeping history.

## Agent behavior

Run scripted turns to inspect provider-facing instructions, current identities and declared participation. Compare a file with built-ins, changed definitions and restored histories. Model output cannot change budgets, instructions, peer equality, visibility or tools through a mode file.

## Memory protocol

A mode is a canonical string on the wire. The previous closed enum probe derives its choices from Serde's unknown-variant error and cannot describe an open family. Pin the built-ins from the parser's registry, probe valid and invalid authored strings and retain authored boundary samples in the surface. Advance the service protocol to refuse older owners during admission.

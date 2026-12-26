# Proposal

## Why

People need to choose which project memory to seal, record the directory recovery key and recognize whether a project is protected. The memory owner already protects new and converted stores, but terminal use needs an explicit choice, a private handoff and honest status about interrupted publication.

## What Changes

- Add `kuru memory seal --yes` for the selected project's stopped store. Warn before conversion about removal and the readable copies that remain.
- Let the user file request sealing for new project stores with `memory.seal_new`. Preserve existing projects and the source format of restored native images.
- Present a first-use recovery key only at a real terminal, outside chat. Accept an explicit recovery input through a hidden prompt for one selected project or backup.
- Show marker-only protection status in both doctor outputs without native credential access. Describe protection, recovery, readable metadata and excluded copies in CLI, configuration, privacy and memory documentation.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sealed-project-memory` covers terminal selection, presentation and recovery.
- `configuration-schema` covers the user-file-only opt-in.
- `local-diagnostics` covers marker-only protection reporting.
- `public-documentation` covers the storage and recovery guarantees and limits.

## Impact

The terminal, configuration parser, published configuration schema, local doctor and reference documentation gain the project protection controls. The default remains plaintext. The commands call existing memory operations without schema changes or a new service protocol. Native replacement and credential-store acceptance are verified independently.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior

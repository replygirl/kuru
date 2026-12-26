# Proposal

## Why

Ordinary conversations attach to a separate project memory owner. It needs the same protection policy and recovery access as an offline inspection, even after the keychain entry is lost. A failed start must explain the key problem without putting the recovery key in process arguments or a conversation.

## What Changes

- Keep the checked starter's ordinary empty lifetime pipe. A recovery request sends one fixed-size value on that private pipe and then uses the normal departure signal.
- Carry the new-project sealing choice separately. Refuse unattended first use and keep existing plaintext projects unchanged.
- Check an explicitly supplied recovery key against the admitted store before returning an attachment, including when a live owner already exists.
- Return key failures from an elected owner in a bounded private record carrying only a starter tag and a refusal code.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sealed-project-memory` covers project owner recovery and first-use enrollment.
- `project-memory-owner` covers private startup, departure and typed diagnostic delivery.

## Impact

The change is confined to the memory facade, owner startup and private launch options. The regular handshake and RPC protocol remain unchanged. User configuration, interactive prompting and native credential integration follow separately.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior

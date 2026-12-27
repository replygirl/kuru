# Proposal

## Why

A Windows update can leave the receipt for a local helper larger than an older release can open. The [Arm64 trace](https://github.com/replygirl/kuru/actions/runs/52095695853/job/161085186985) reached cleanup after the parent exited, recorded a pending old image and saw access denied when checking its name. Windows can keep a file pending deletion until a handle that shares deletion closes.

## What Changes

After an uncertain removal, give the Windows helper a bounded, read-only opportunity to confirm that the exact displaced name has disappeared. Keep the existing checked receipt and rollback rules. A sharing refusal, an occupied name, invalid evidence or a wait that expires must retain recovery evidence. Never issue a second deletion against the name while waiting.

## Capabilities

### Modified Capabilities

## Impact

Windows update cleanup, its native tests and the installation guide. No changes to update authority, package limits, receipt format, dependencies, release workflow or the normal successful path.

## Surfaces

- [ ] interactive
- [x] deploy — Windows replacement and recovery
- [ ] integration
- [ ] agent-behavior

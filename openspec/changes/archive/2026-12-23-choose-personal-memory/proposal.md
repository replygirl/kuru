# Proposal

## Why

A person may want continuity across trusted projects and privacy in others. The choice must follow the project's worktrees and respect which recipient may see personal context.

## What Changes

- Offer a brief, nonblocking personal memory choice once the interactive session is ready. Show its status and let the person inspect or change it with `/personal`.
- Store the decision in checked private project state. Keep it separate from ancestor discovery. A missing answer grants no access. A headless session can only use an existing answer.
- Tie permission to the exact personal identity and physical store. Use the private destination checks for an external recipient. Accept one informed first-use action when the current recipient is shown, and require explicit review for an unknown or changed recipient.
- Test real terminal and noninteractive launches, worktrees, independent child projects, stale decisions and withheld destinations. Document recovery and the limits of this choice.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `personal-memory` gains a private project switch and checked destination authorization.

## Impact

- Extends the existing private memory-choice record in `packages/kuru-memory` with an optional field. Existing records have no answer.
- Adds session selection and disclosure checks in `packages/kuru-runtime`, plus commands, status, authorization and terminal fixtures in `apps/kuru-tui`.
- Updates memory and command documentation. No SQL changes, private protocol changes, prompt content, new mode declarations or dream publication in this slice.

## Surfaces

- [x] interactive — first-use offer, status, informed approval and explicit refusal
- [ ] deploy
- [x] integration — project selection, durable private state and destination authorization
- [ ] agent-behavior

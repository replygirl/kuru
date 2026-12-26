# Proposal

## Why

A part with permission to act can find that the task depends on the person's choice. Today it has to end the turn to ask a question, and a separate prompt can lose the connection to the work already done.

## What Changes

- Offer `ask_user` to parts eligible for ordinary tools. Reject explicit denials. Default to one direct human question and avoid duplicate prompts under an ask rule.
- Let the local foreground terminal answer or dismiss. Return a structured unavailable result without waiting when nobody can answer.
- Record the part and its question with the person's answer or dismissal on this public turn. Preserve the public record on replay, resume and fork, and keep ordinary input, private work and MCP replies separate.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` adds a permission-checked question with one local respondent.
- `session-lifecycle` preserves attributed exchanges on public turns, including retries and interruptions.
- `interactive-composer` presents a part's question and accepts a deliberate response.

## Impact

Core permission vocabulary and published schema, connector question and execution boundaries, runtime tool accounting and history, checked memory checkpoints and private wire pin, terminal input and transcript, related tests and documentation. No new storage table, external API, hosted search, shell background execution or remote responder.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior

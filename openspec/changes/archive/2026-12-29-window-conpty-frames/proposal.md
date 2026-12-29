# Proposal

## Why

Windows console hosts can join neighboring rows in a logical text dump. On the first Window PR run, the native tests missed visible replies, card results, review prompts and the caret after typing a combining sequence.

## What Changes

- In the terminal test drivers, locate replies, card states and highlighted words using the physical cells that ConPTY painted.
- Check the visible editor and caret during permission review and recall. Preserve the literal prompt, permission and file-effect assertions.

## Impact

Only terminal tests and fixtures. Exercise the same Windows input, decisions and assertions, with small local regression cases for the changed observations. No change to the product or check selection.

## Surfaces

- [x] interactive — terminal test observations
- [ ] deploy — runtime and deployment topology
- [ ] integration — third-party contracts
- [ ] agent-behavior — model behavior and prompts

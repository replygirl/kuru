# Proposal

## Why

The current Ratatui interface gives a single stack of activity, transcript and editing controls different spacing and emphasis than the chosen Round 7 H design. Bringing its layout to native terminal cells requires keeping real user state intact through different widths, approvals and live updates.

## What Changes

- Move visual hierarchy into a responsive H layout for the header, turn pairs, activity, parts, editor, status, themes and secondary surfaces. Keep compact fallback layouts and the existing linear interface.
- Use the existing public runtime projections, modes, keyboard map, draft and grapheme editing, selection, scrolling, approval safeguards and tool call identities. Real parts, calls and prices remain authoritative. Preserve bounded rendering and static or monochrome operation.
- Retain all commands, workflows, config, bindings, notification behavior and input effects. Exclude prototype controls, fabricated states, new folding behavior, and changes to providers, storage or runtime semantics.

## Impact

`apps/kuru-tui` renderer and layout-dependent hit testing, tests and terminal presentation documentation. No new public API, runtime assets, dependencies, storage or release changes.

## Surfaces

- [x] interactive — visible presentation
- [ ] deploy — runtime and deployment topology
- [ ] integration — third-party contracts
- [ ] agent-behavior — model behavior and prompts

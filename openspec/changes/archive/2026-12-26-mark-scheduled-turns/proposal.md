# Proposal

## Why

A scheduled check-in starts from a purpose the person set earlier. The conversation must show that distinction after restart, and a scheduled turn cannot wait for someone else to answer a permission prompt.

## What Changes

Mark the source of an unattended turn in its receipt, immutable public history and person-facing views. Preserve normal peer selection, safety, memory and tool policy. Respect explicit check-in denial in the reviewed workspace and exclude interactive reviewers, attachments and unverified replays.

## Capabilities

### New Capabilities

### Modified Capabilities

- `scheduled-check-ins` — admission, attribution, recovery and safety for a scheduled channel turn.

## Impact

Extend the core permission selector and its configuration schema, memory channel source and private service contract, runtime admission and journal, user-facing history and documentation. Ordinary turns retain their current shape. New scheduled text uses journal format 8 and service protocol 2.40. No built-in mode definition, SQL schema, operating system job or live platform access changes.

## Surfaces

- [x] interactive — scheduled origin in terminal history
- [ ] deploy
- [x] integration — permission rules, journal and private service contract
- [x] agent-behavior — the admitted purpose runs under the selected mode's existing rules

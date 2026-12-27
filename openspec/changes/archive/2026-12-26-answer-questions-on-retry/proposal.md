# Proposal

## Why

A retry launched from the terminal carries a local respondent. The runtime discards the input inbox for that submission, so an actor cannot reserve its question slot even when the turn can safely run.

## What Changes

Connect the active inbox to the eligible interactive retry. Preserve deduplication and leave noninteractive retries without a respondent.

## Capabilities

### Modified Capabilities

## Impact

The shared runtime driver, retry submission, input inbox and terminal fixtures. The existing command and durable record formats stay the same.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior

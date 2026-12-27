# Proposal

## Why

An authored mode with 36 parts draws names over other names on the welcome screen and writes numbers over other numbers in the sidebar. On a 156 by 41 terminal the roster pushes Activity out of view. Even at 90 rows the sidebar clips both sent and omitted contributions to the same text. The runtime already reports which drafts failed to fit.

## What Changes

Keep each peer marker readable in the space available, preserve the existing portraits where they fit and retain a route to the full roster. Leave space for recent activity on wide terminals and make a missed contribution recognizable even when a long name must be clipped. Keep the turn, contribution limits, private content and route history unchanged.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Terminal scenes, sidebar and activity in `apps/kuru-tui`, their behavior tests and the usage guide. Existing mode files and command interfaces stay compatible.

## Surfaces

- [x] interactive — terminal welcome screen and activity
- [ ] deploy
- [ ] integration
- [ ] agent-behavior

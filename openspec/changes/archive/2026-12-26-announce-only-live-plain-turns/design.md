# Design

## Context

The plain display emits lines to a terminal. Redrawing a page for navigation can read old speech again, and an incoming question can change the meaning of the remaining draft keys.

## Decisions

Track the newest page independently of navigation and retain a bounded set of its identities across a display clear. Keep the initial omission announcement and silence later paging counts. Apply the existing unfinished-line guard to fresh questions. Follow ordinary mention boundaries and remeasure the terminal after an editor handoff.

## Risks / Trade-offs

Tracking every seen identity would grow over long sessions. Bound state to the live window and verify new results still arrive. Only a distinct paste event can be rejected as a paste.

## Operational surface

The existing plain mode and screen-reader output share the same keyboard and approval authority. Tests use local terminal events and disposable sessions.

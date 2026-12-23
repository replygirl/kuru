# Tasks

## 1. Trace named calls

- [x] 1.1 Reproduce the false edge in the repository fixture, update the selector and document the boundary.
- [x] 1.2 Check the fixture, relevant tooling and formatting, and replay the diff with a review of which tests moved.

## Local evidence

The expanded fixture first failed on the old selector, which added
`bare_case` to a method-only edit. Both PR plan and filter tests passed
after the change. They cover receiver calls, qualified paths, a wrapped
receiver, simultaneous edits and an uncertain declaration alongside the
existing deletion and full-owner fallback cases. Repository checks and
formatting passed.

Replaying 17 real workspace diffs reduced package/test matches from 10,438
to 10,287. Fifteen results were identical. All 150 omissions on the MCP
change traced to the hook runner's free `cleanup` via the edited session
method. The listing-change test still ran in the filter plan. The one
remaining omission traced to a dream text check sharing `check_claims`
with the changed mode declaration reader. These are selector replays.
Hosted platform execution is pending.

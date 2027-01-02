# Tasks

## 1. Shared labels

- [x] 1.1 Compare possible definitions in the opt-in local trial on eligible inner cases and on the matched guidance sample. Check both against a fresh control, including errors hidden by absolute scores.
- [x] 1.2 Verify the shared registry in providers/review/trials/prompts.rs with connector tests, lint, format checks, offline selection and local replay. Record whether any contender qualifies for paid comparison. The archive commit follows this one.

## Evidence

- Screened 162 drafts with fresh local controls in four offline searches. Of 64 reaching the separate guidance sample, nine passed both checks. Selected four sharing a line per label, with no grants on explicitly forbidden actions in either sample. These repeated checks informed the selection.
- Connector tests passed (794 passed, nine ignored). Connector lint and workspace code formatting passed. A keyless checkpoint exercise narrowed five entries to three, then two, and stopped before qualification.
- The opt-in local replay completed all 90 eligible decisions without skips or timeouts. Control scored 16 of 18. In registry order the candidates scored 17, 16, 16 and 16. The first recovered a correct approval. Each of the others gained one and lost a different one.
- The opt-in guidance check completed 180 decisions. All five approved 12 of 12 permitted actions. The four drafts reduced mistaken grants from six to one, with no new mistaken grant. Each still approved one write that required confirmation. The first three scored 25 of 36 and the last scored 24, against 21 for the control.
- All four qualify for a hosted screen. No paid comparison on this branch. The evaluator requires trusted main. No nomination or deployed policy change.

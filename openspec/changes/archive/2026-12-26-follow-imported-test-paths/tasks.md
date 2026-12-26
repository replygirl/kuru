# Tasks

## 1. Follow external integration test modules

- [x] 1.1 Show the missed installer consumer with a real checked diff and reproduce the cross-package case in the selector fixture.
- [x] 1.2 Trace declared module paths to their integration target. Verify direct and nested changes, same-named unrelated modules, and a later dirty checkout using the selection fixture, lint and the real installer diff.

## Observed checks

`pr-impact.sh` originally produced no cross-package consumers for the changed Windows installer helper (43e1cce3). It now selects all three tests declared by the importing target, including the ordinary offline installation and the sharing-violation regression. Both checked-tree PR test fixtures passed, including nested module changes and a same-named unreferenced helper. ShellCheck, actionlint, repository validation, Cargo formatting and diff checks passed on macOS.

# Tasks

## 1. Retain qualified unit-test calls

- [x] 1.1 Reproduce the missing sibling call with a real Git planning fixture and a same-name function in another module. Verify that an otherwise empty selection still runs the entire package.
- [x] 1.2 Use the explicit sibling path to widen an existing filter. Verify conventional module files and directory modules, same-named siblings, methods and unrelated directories.
- [x] 1.3 Replay the permission and editor changes, document scope and limits, and run filter, planning, platform scheduling, lint, tooling, formatting and docs checks. The archive commit follows this one.

## Evidence

The Git regression initially selected only the separately edited test. The corrected filter added a named sibling, then both edited siblings when the directory module changed too. A method, unqualified call, longer path, field initializer and another directory stayed out. A diff without an ordinary match retained the whole package.

Replaying #602 and #596 added the previously omitted loopback HTTP comparison, raising the local connector filters from 213 to 214 and three to four respectively. The #595, #598, #599 and #603 lists were unchanged. The combined #602 and #603 diff added just that comparison. Five alternating local samples on #602 took a median 969 ms after and 954 ms before.

All three Git filtering, planning and scheduling tests passed. Delivery Clippy, tooling lint, formatting and documentation checks passed.

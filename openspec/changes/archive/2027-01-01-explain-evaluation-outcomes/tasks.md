# Tasks

## 1. Content-free evidence

- [x] 1.1 Exercise calibrated labels in choices/eval/tests.rs and verify that reordered answers, risk vetoes and uncertainty retain the correct scores without arbitrary response data.
- [x] 1.2 Exercise the runtime reports in harness/modes/checks.rs and verify the sequence of tool outcomes and stop reasons without arguments, arbitrary names, model text, files or notes.
- [x] 1.3 Document the records and verify both offline evaluation suites, lint, format and the documentation site. The archive commit follows this one.

## Evidence

All 14 offline provider review tests passed, including reversed answers, a vetoed approval and an uncertain high-probability choice. The permission controls and five offline harness checks passed, including the scripted trials in all six modes and a trace with an unknown tool. Both affected Clippy tasks, formatting and docs checks passed. Paid tests remain separate manual runs on trusted main.

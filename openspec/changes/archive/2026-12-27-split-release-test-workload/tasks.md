# Tasks

## 1. Release test scheduling

- [x] 1.1 Add a workflow regression that fails on the single worker and checks the complete matrix, gated planning and native fixture command.
- [x] 1.2 Run the terminal and package suites on separate workers, compare the resolved test commands with `mise run test` under the workflow pin, and pass the release contracts and tooling lint.
- [x] 1.3 Document the split and its failure behavior in the operator guide and check the docs build. The archive commit follows this one

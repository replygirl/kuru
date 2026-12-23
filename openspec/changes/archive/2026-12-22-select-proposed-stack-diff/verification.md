# Verification

## 1. GitHub's merge diff [critical]

- [x] 1.1 @integration (agent) reproduce with the actual two GitHub merge objects and a wrong head -> On macOS the workflow step selected delivery from 2f420e8d, then only static checks on fd6695c9. It failed on a different head, different checkout or Git diff error. The tooling task passed actionlint, shellcheck and repository checks.
- [~] 1.2 @runtime (agent) run ci-gate on a GitHub Actions ubuntu-latest stacked proposal -> defer: this follow-up requires a GitHub-hosted run on the new stack after push. Prior run 51198824680 recorded the rejected first parent.

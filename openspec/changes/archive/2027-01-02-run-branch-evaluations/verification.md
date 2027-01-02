# Verification

## 1. Run both evaluation tools on a branch [critical]

- [x] 1.1 @integration (agent) Run the built permission and harness entry points in isolated environments on macOS -> all 15 checks passed. On main and a nested branch the live tests reached the missing-key error. Tag, unrelated repository, PR event, repeated attempt and missing ref type failed the common dispatch check. The harness also rejected a different service. The actual permission checkpoint advanced a keyless 50-case plan on a nested branch.
- [x] 1.2 @runtime (agent) Dispatch both workflows on GitHub-hosted Ubuntu -> [Permission evaluations](https://github.com/replygirl/kuru/actions/runs/53346019657) and [Harness evaluations](https://github.com/replygirl/kuru/actions/runs/53346000026) completed on attempt one of `evals` commit `4adc6366b56f1ef3e8a07eafb8c724e28abaa7a2` before the workflow PR. No PR targeted or originated from that branch. All three services returned 32 smoke results each. The harness produced twelve complete Flex trials across six modes.

## 2. Confirm command scope

- [x] 2.1 @integration (agent) Compare the three assistants' literal command lists and run the Codex policy checker with both project rule files -> the 12 allowed commands agreed. All 12 matched the complete argv. Nine negative checks including a different repo, release, duplicate ref, additional input, wrong branch and general dispatch received no automatic grant.

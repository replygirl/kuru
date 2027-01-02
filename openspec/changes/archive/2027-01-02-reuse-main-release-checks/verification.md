# Verification

## 1. Validate the dispatch before planning [critical]

- [x] 1.1 @integration (agent) exercise the lookup with isolated GitHub responses and the delivery workflow contracts -> the real Bash and jq lookup accepted the second-page gate on attempt two and rejected wrong workflows, events, branches, commits, repositories, duplicate or incomplete results, API failures, stale jobs, and a rerun during the query. Both YAML contracts passed.
- [x] 1.2 @integration (agent) read real workflow and job evidence from GitHub, including a rerun and a failing main push -> read-only GitHub calls accepted main push [53189427005 attempt 2](https://github.com/replygirl/kuru/actions/runs/53189427005/attempts/2) and rejected [53289620254](https://github.com/replygirl/kuru/actions/runs/53289620254).
- [~] 1.3 @runtime (human) observe the next authorized Release on GitHub-hosted Ubuntu -> defer: the workflow has publication authority and requires a separately authorized main dispatch. Observe both prerequisites before planning and record dispatch-to-commit time.

## 2. Preserve quality and recovery

- [x] 2.1 @integration (agent) run delivery tests, tooling lint, documentation checks and the pinned advisory tasks -> the delivery suite passed 561 tests and exposed one ambiguous concurrency fixture. After anchoring that fixture, all 85 active release-contract tests passed, including all 46 workflow cases. Delivery lint, format:code, lint:tooling, docs:check, cospec:validate and managed checks passed. The pinned refresh and scan read 1,729 advisories and checked 725 dependencies at ae01905b8ba5ef37fcc122b6b729139ce497db33 with no findings.

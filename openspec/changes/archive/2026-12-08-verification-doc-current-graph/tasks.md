# Tasks

## 1. Correct the verification description

- [x] 1.1 Rewrite the hosted-CI paragraph of `docs/verification.md` to match `ci.yml`, `native-tests.yml` and `quality.yml` and verify each claim against its workflow line, with no Intel macOS runner and no fixed Windows shard set remaining.
- [x] 1.2 Rewrite the Release-workflow paragraph to match `release.yml` (signing, notarization, staged publisher verification, Homebrew acceptance, tap update, retained packages) and verify each claim against its workflow line.
- [x] 1.3 Trim the note under the v0.3.2 record to the historical caveat and the v0.12.0 Release run link and verify by reading the file that the signing and Homebrew facts are stated once.

## 2. Verification

- [x] 2.1 Run `mise run docs:check`, `mise run cospec:validate` and `mise run cospec:managed:check`, and record observed results below.

Archive this record through Cospec before the final branch commit.

## Observed evidence

On 2026-12-08, from main `11ec08c2`: every claim in the two rewritten paragraphs
was read against `.github/workflows/ci.yml`, `native-tests.yml`, `quality.yml`,
`bundle-build.yml` and `release.yml` and the mise tasks they invoke
(`coverage:merge`, `test:homebrew`, `sign:macos`, `verify:staged-windows`). No
workflow line names an Intel macOS runner or `x86_64-apple-darwin`. The workflows
are unchanged between the v0.12.0 release commit `6997e744` and this base, so the
[v0.12.0 Release run](https://github.com/replygirl/kuru/actions/runs/47936990117)
(all jobs successful: five builds, both Windows signing jobs, five staged legs,
both published-Windows checks, tap update) is observed evidence for the release
path. The claims were not re-derived from that run beyond reading its job list.

`mise run docs:check` exited 0. `mise run cospec:validate` exited 0 with 0 errors.
`mise run cospec:managed:check` exited 0 with no drift. Strict change validation
reported 0 errors and 0 warnings, and the apply gate exited 0 (clear).

Not run: cargo tests and coverage, because no Rust, workflow, test or dependency
file changes. Hosted CI on the PR remains the merge requirement.

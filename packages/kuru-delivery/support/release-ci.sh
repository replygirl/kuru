#!/usr/bin/env bash
# Only main push CI covers the full suite. Pull requests have their own
# narrower job with the same ci-gate name. Never search by check name alone.
set -euo pipefail

fail() {
    printf '::error::%s\n' "$1" >&2
    exit 1
}

repo=${GITHUB_REPOSITORY:?expected the dispatch repository}
sha=${GITHUB_SHA:?expected the dispatch commit}
[[ $GITHUB_REF == refs/heads/main && $GITHUB_EVENT_NAME == workflow_dispatch ]] ||
    fail 'Dispatch Release on the main branch.'
[[ $sha =~ ^[0-9a-f]{40}$ ]] || fail 'Invalid dispatch commit.'

# Query without a success filter. A failed or pending rerun must invalidate
# earlier evidence, and multiple candidate runs are ambiguous.
ci_run() {
    gh api "repos/$repo/actions/workflows/ci.yml/runs?event=push&branch=main&head_sha=$sha&per_page=2" |
        jq -er --arg repo "$repo" --arg sha "$sha" '
            select(.total_count == 1 and (.workflow_runs | length) == 1)
            | .workflow_runs[0]
            | select(.repository.full_name == $repo and .head_repository.full_name == $repo
                     and .path == ".github/workflows/ci.yml" and .event == "push"
                     and .head_branch == "main" and .head_sha == $sha
                     and .status == "completed" and .conclusion == "success")
            | [.id, .run_attempt] | select(all(.[]; type == "number" and . > 0 and . == floor))
            | @tsv'
}

evidence=$(ci_run) ||
    fail "Expected one successful main push CI run for $sha. Check Actions and rerun Release after CI passes."
read -r run attempt <<< "$evidence"
url="https://github.com/$repo/actions/runs/$run/attempts/$attempt"

# A partial rerun can include jobs from older attempts in the latest list.
# The aggregate itself must have passed on this attempt, even on later pages.
gh api --paginate "repos/$repo/actions/runs/$run/jobs?filter=latest&per_page=100" |
    jq -es --argjson run "$run" --argjson attempt "$attempt" --arg sha "$sha" '
        .[0].total_count as $count
        | select(all(.[]; .total_count == $count and (.jobs | type) == "array"))
        | [.[].jobs[]] | select(length == $count)
        | map(select(.name == "ci-gate"))
        | length == 1 and .[0].run_id == $run and .[0].run_attempt == $attempt
          and .[0].head_sha == $sha and .[0].status == "completed"
          and .[0].conclusion == "success"' >/dev/null ||
    fail "Missing or unsuccessful ci-gate for $sha. Check $url."

# Detect a rerun starting between the run and job queries.
current=$(ci_run) || fail "CI evidence became unavailable for $sha. Check $url and rerun Release."
[[ $current == "$evidence" ]] || fail "CI attempt changed for $sha. Check $url and rerun Release."
printf 'Verified main CI for %s at %s\n' "$sha" "$url"

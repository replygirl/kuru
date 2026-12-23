#!/usr/bin/env bash
# Emit only known task addresses and tool names. A path from a PR never
# becomes shell syntax or a workflow output, even if it contains a newline.
set -euo pipefail
base=${1:?expected base}
head=${2:?expected head}
changed() {
    local status=0
    git diff --quiet --no-ext-diff --no-renames "$base" "$head" -- "$@" || status=$?
    if ((status > 1)); then exit "$status"; fi
    ((status == 1))
}

checks=()
tests=()
tools=(github:aligned-team/cospec)
if changed '*.rs' '*.toml' .rustfmt.toml .taplo.toml; then
    checks+=(format:code)
    tools+=(aqua:tamasfe/taplo)
fi
if changed .github scripts hk.pkl AGENTS.md CLAUDE.md '*/Cargo.toml' Cargo.toml \
        '*/mise.toml' mise.toml packages/kuru-delivery 'apps/kuru-docs/package*.json'; then
    checks+=(lint:tooling)
    tools+=(aqua:koalaman/shellcheck aqua:rhysd/actionlint)
fi
if changed apps/kuru-docs packages/kuru-delivery/src/docs.rs mise.toml mise.lock; then
    checks+=(docs:check)
fi

# Shared dependency changes can affect every crate. Otherwise compile and
# test the owners, including both sides of a cross-package move.
shared=false
dependency_owners=
if changed .cargo rust-toolchain.toml; then
    shared=true
elif changed Cargo.toml Cargo.lock 'apps/*/Cargo.toml' 'packages/*/Cargo.toml'; then
    dependency_owners=$(bash "$(dirname "$0")/pr-impact.sh" "$base" "$head" --cargo)
    if [[ -z $dependency_owners ]]; then shared=true; fi
fi
reach=
consumers=
if ! "$shared"; then
    reach=$(bash "$(dirname "$0")/pr-impact.sh" "$base" "$head")
    consumers=$(cut -d' ' -f1 <<< "$reach" | sort -u)
fi
for manifest in apps/*/Cargo.toml packages/*/Cargo.toml; do
    project=${manifest%/Cargo.toml}
    [[ $project =~ ^(apps|packages)/[a-z0-9-]+$ && -f $manifest ]] || exit 1
    if "$shared" || changed "$project" || grep -Fxq "$project" <<< "$dependency_owners" || {
        [[ $project == packages/kuru-delivery ]] && changed .github/workflows scripts
    }; then
        checks+=("//$project:lint")
        tests+=("//$project:test")
    else
        if grep -Fxq "$project" <<< "$consumers"; then tests+=("//$project:test"); fi
        if changed clippy.toml; then checks+=("//$project:lint"); fi
    fi
done
if ((${#checks[@]})); then tools+=(rust); fi
checks+=(cospec:validate cospec:managed:check)
# Even a test without cfg annotations can depend on native filesystem,
# process or terminal behavior. Tooling-only diffs keep their Linux checks.
hosts='["ubuntu-latest"]'
if (( ${#tests[@]} )) && { "$shared" || [[ -n $dependency_owners ]] || changed 'apps/kuru-tui' 'packages/*/*.rs' \
        'packages/*/Cargo.toml' 'packages/*/mise.toml' 'packages/*/tests' \
        packages/kuru-delivery/support/install.sh packages/kuru-delivery/support/install.ps1; }; then
    hosts='["ubuntu-latest","macos-latest","windows-latest"]'
fi
printf 'hosts=%s\n' "$hosts"
printf 'tools=%s\nchecks=%s\n' "${tools[*]}" "${checks[*]}"
# The cross-crate walk already counts links to individual tests. A
# selection of 200 names can occupy 15-25 minutes on its own on Windows.
# Provision a separate worker for that package, even when there are only
# two or three owners. This estimate never changes which tests execute.
small=()
large=()
for ((i=0; i<${#tests[@]}; i++)); do
    task=${tests[i]}
    project=${task#//}
    project=${project%:test}
    if "$shared" || grep -Fxq "$project" <<< "$dependency_owners"; then
        # Full Cargo fallback. Estimate using the proposed tree's test
        # declarations, including platform-specific ones.
        status=0
        count=$(git grep -h -E '^[[:space:]]*#\[(tokio::)?test(\(|\])' "$head" -- "$project/*.rs" | wc -l) || status=$?
        if ((status > 1)); then exit "$status"; fi
    else
        count=$(awk -v p="$project" '$1 == p { n++ } END { print n+0 }' <<< "$reach")
    fi
    if ((count >= 200)); then large+=("$task"); else small+=("$task"); fi
done
groups=$(( (${#small[@]} + 3) / 4 ))
workers=$(( groups + ${#large[@]} ))
if ((workers == 0)); then workers=1; fi
printf 'batches=['
for ((i=0; i<workers; i++)); do
    batch=()
    if ((i < groups)); then
        for ((j=i; j<${#small[@]}; j+=groups)); do
            batch+=("${small[j]}")
        done
    elif ((i - groups < ${#large[@]})); then
        batch+=("${large[i-groups]}")
    fi
    if ((i)); then printf ','; fi
    # Only the validated task addresses above enter this string.
    printf '{"id":%d,"tests":"%s"}' "$((i+1))" "${batch[*]-}"
done
printf ']\n'

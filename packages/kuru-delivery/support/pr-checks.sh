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
consumers=
if ! "$shared"; then
    consumers=$(bash "$(dirname "$0")/pr-impact.sh" "$base" "$head" | cut -d' ' -f1 | sort -u)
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
# Eight full suites exceeded one Windows job. Distribute the selected
# owners round-robin, with one worker even for a static-only change.
workers=$(( (${#tests[@]} + 3) / 4 ))
if ((workers == 0)); then workers=1; fi
printf 'batches=['
for ((i=0; i<workers; i++)); do
    batch=()
    for ((j=i; j<${#tests[@]}; j+=workers)); do
        batch+=("${tests[j]}")
    done
    if ((i)); then printf ','; fi
    # Only the validated task addresses above enter this string.
    printf '{"id":%d,"tests":"%s"}' "$((i+1))" "${batch[*]-}"
done
printf ']\n'

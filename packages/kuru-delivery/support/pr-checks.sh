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
arm=()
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

# Compare complete release sections so package overrides and removals count.
manifest_part() {
    local entry
    entry=$(git ls-tree --name-only "$1" -- Cargo.toml)
    if [[ -n $entry ]]; then
        git cat-file blob "$1:Cargo.toml" | awk -v wanted="$2" '
            BEGIN { part = "other" }
            /^[[:space:]]*\[/ {
                part = /^[[:space:]]*\[[[:space:]]*profile[[:space:]]*\.[[:space:]]*release[[:space:]]*[].]/ ? "release" : "other"
            }
            part == wanted { print }
        '
    fi
}
package=false
other_manifest=false
if changed Cargo.toml; then
    old_release=$(manifest_part "$base" release)
    new_release=$(manifest_part "$head" release)
    if [[ $old_release != "$new_release" ]]; then package=true; fi
    old_other=$(manifest_part "$base" other)
    new_other=$(manifest_part "$head" other)
    if [[ $old_other != "$new_other" ]]; then other_manifest=true; fi
fi
if changed packages/kuru-memory/support/dolt-assets.json packages/kuru-connectors/support/speech-model.json; then
    package=true
fi

# Shared dependency changes can affect every crate. Otherwise compile and
# test the owners, including both sides of a cross-package move.
shared=false
dependency_owners=
if changed .cargo rust-toolchain.toml; then
    shared=true
elif "$other_manifest" || changed Cargo.lock 'apps/*/Cargo.toml' 'packages/*/Cargo.toml'; then
    dependency_owners=$(bash "$(dirname "$0")/pr-impact.sh" "$base" "$head" --cargo)
    case $dependency_owners in
        '') shared=true ;;
        none) dependency_owners= ;;
    esac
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
        [[ $project == packages/kuru-delivery ]] && changed .github/workflows .github/actions scripts
    }; then
        checks+=("//$project:lint")
        tests+=("//$project:test")
    else
        if grep -Fxq "$project" <<< "$consumers"; then tests+=("//$project:test"); fi
        if changed clippy.toml; then checks+=("//$project:lint"); fi
    fi
    # Only main prepares the Windows Arm Dolt build for these three owners.
    case $project in
        apps/kuru-tui|packages/kuru-memory|packages/kuru-runtime) continue ;;
    esac
    # Match Windows modules and their embedded inputs, including removals.
    if changed ":(glob)$project"/{src,tests}/'**/windows'{.rs,'_*.rs','/**'}; then
        arm+=("//$project:test")
    fi
done
if ((${#checks[@]})); then tools+=(rust); fi
checks+=(cospec:validate cospec:managed:check)
# Even a test without cfg annotations can depend on native filesystem,
# process or terminal behavior. Tooling-only diffs keep their Linux checks.
native=$package
if (( ${#tests[@]} )) && { "$shared" || [[ -n $dependency_owners ]] || changed 'apps/kuru-tui' 'packages/*/*.rs' \
        'packages/*/Cargo.toml' 'packages/*/mise.toml' 'packages/*/tests' \
        packages/kuru-delivery/support/install.sh packages/kuru-delivery/support/install.ps1; }; then
    native=true
fi
if (( ${#arm[@]} )); then native=true; fi
hosts='["ubuntu-latest"]'
if "$native"; then
    hosts='["ubuntu-latest","macos-latest","windows-latest"]'
fi
printf 'hosts=%s\n' "$hosts"
# A shared build change affects the linked binaries and their instrumented
# forms, even if no application source lines changed.
printf 'shared=%s\n' "$shared"
printf 'tools=%s\nchecks=%s\n' "${tools[*]}" "${checks[*]}"
# Extend the matrix only with these owners, one native task per worker.
if (( ${#arm[@]} )); then
    printf 'include=['
    for ((i=0; i<${#arm[@]}; i++)); do
        if ((i)); then printf ','; fi
        printf '{"os":"windows-11-arm","batch":{"id":%d,"tests":"%s"}}' "$((i+1))" "${arm[i]}"
    done
    printf ']\n'
fi
# Let the runner estimate the same selection it will execute. Reuse the
# workspace walk across owners. A large fallback needs its own worker too.
small=()
dedicated=()
for ((i=0; i<${#tests[@]}; i++)); do
    task=${tests[i]}
    # Run Windows platform probes without waiting for the app.
    if [[ $task == //packages/kuru-platform:test ]] && changed packages/kuru-platform/src/windows; then
        dedicated+=("$task")
        continue
    fi
    count=$(bash "$(dirname "$0")/pr-tests.sh" "$base" "$head" "$task" --count <<< "$reach")
    if ((count >= 200)); then dedicated+=("$task"); else small+=("$task"); fi
done
groups=$(( (${#small[@]} + 3) / 4 ))
workers=$(( groups + ${#dedicated[@]} ))
if ((workers == 0)) && ! "$package"; then workers=1; fi
printf 'batches=['
for ((i=0; i<workers; i++)); do
    batch=()
    if ((i < groups)); then
        for ((j=i; j<${#small[@]}; j+=groups)); do
            batch+=("${small[j]}")
        done
    elif ((i - groups < ${#dedicated[@]})); then
        batch+=("${dedicated[i-groups]}")
    fi
    if ((i)); then printf ','; fi
    # Only the validated task addresses above enter this string.
    printf '{"id":%d,"tests":"%s"}' "$((i+1))" "${batch[*]-}"
done
if "$package"; then
    if ((workers)); then printf ','; fi
    printf '{"id":%d,"tests":"","package":true}' "$((workers+1))"
fi
printf ']\n'

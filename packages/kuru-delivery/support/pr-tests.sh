#!/usr/bin/env bash
# The workflow has already selected this package from the checked merge.
# Only simple Rust identifiers may become libtest arguments.
set -euo pipefail
export LC_ALL=C
base=${1:?expected base}
head=${2:?expected head}
task=${3:?expected package test task}
[[ $task =~ ^//((apps|packages)/[a-z0-9-]+):test$ ]] || exit 2
project=${BASH_REMATCH[1]}

# Full owners for delivery, dependency/build inputs, fixtures outside Rust
# and removals (including the old side of a rename). Fail on Git errors.
full_if_changed() {
    local status=0
    git diff --quiet --no-ext-diff --no-renames "$@" || status=$?
    if (( status > 1 )); then exit "$status"; fi
    if (( status == 1 )); then exec mise run "$task"; fi
}
if [[ $project == packages/kuru-delivery ]]; then exec mise run "$task"; fi
full_if_changed "$base" "$head" -- .cargo rust-toolchain.toml \
    "$project" ":(exclude)$project/*.rs"
full_if_changed "$base" "$head" -- "$project/build.rs" "$project/tests/fixtures"
full_if_changed --diff-filter=D "$base" "$head" -- "$project"

# Keep the owner's own matches even when another package defines a
# same-named function. A consumer hit cannot cancel an owner's full fallback.
impact=$(dirname "$0")/pr-impact.sh
status=0
git diff --quiet --no-ext-diff "$base" "$head" -- Cargo.toml Cargo.lock 'apps/*/Cargo.toml' 'packages/*/Cargo.toml' || status=$?
if ((status > 1)); then exit "$status"; fi
if ((status == 1)); then
    owners=$(bash "$impact" "$base" "$head" --cargo)
    if [[ -z $owners ]] || grep -Fxq "$project" <<< "$owners"; then exec mise run "$task"; fi
fi
local_names=$(bash "$impact" "$base" "$head" "$project")
if [[ -z $local_names ]]; then full_if_changed "$base" "$head" -- "$project"; fi
consumers=$(bash "$impact" "$base" "$head" | awk -v p="$project" '$1 == p { print $2 }')
names=$(printf '%s\n' "$local_names" "$consumers" | sed '/^$/d' | sort -u)
if [[ -z $names ]]; then mise run "$task"; exit; fi
# Windows mise tasks can pass through cmd.exe. Leave room for the
# launcher and Cargo arguments. Validated names are ASCII, one byte each.
limit=6144
while IFS= read -r name; do
    [[ $name =~ ^[a-zA-Z_][a-zA-Z0-9_]*$ ]] || exit 2
    if (( ${#name} > limit )); then exec mise run "$task"; fi
done <<< "$names"

# An ignored or platform-specific case may be absent on this host. Check
# execution across batches. pipefail stops on the first unsuccessful task.
output=$(mktemp)
trap 'rm -f "$output"' EXIT
filters=()
bytes=0
run_batch() {
    printf 'Testing %s with filters %s\n' "$project" "${filters[*]}"
    # The loop's stdin holds the remaining filters. A child that reads
    # piped input must see EOF and cannot consume a later batch.
    mise run "$task" -- -- "${filters[@]}" </dev/null 2>&1 | tee -a "$output"
}
while IFS= read -r name; do
    if (( bytes + ${#name} > limit )); then
        run_batch
        filters=()
        bytes=0
    fi
    filters+=("$name")
    bytes=$((bytes + ${#name} + 1))
done <<< "$names"
run_batch
if ! grep -Eq 'test result: ok\. [1-9][0-9]* passed' "$output"; then
    echo 'No runnable test matched. Running the full package.'
    mise run "$task"
fi

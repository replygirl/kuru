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
mode=${4:-run}
[[ $mode == run || $mode == --count ]] || exit 2

# In planning mode report the proposed tree's test declarations, including
# platform-specific ones. The actual runner always delegates to the owner.
full_suite() {
    if [[ $mode == run ]]; then exec mise run "$task"; fi
    local status=0
    git grep -h -E '^[[:space:]]*#\[(tokio::)?test(\(|\])' "$head" -- "$project/*.rs" | wc -l || status=$?
    if ((status > 1)); then exit "$status"; fi
    exit 0
}

# Use the full owner for build inputs and removals, including the old
# side of a rename. Fail on Git errors.
full_if_changed() {
    local status=0
    git diff --quiet --no-ext-diff --no-renames "$@" || status=$?
    if (( status > 1 )); then exit "$status"; fi
    if (( status == 1 )); then full_suite; fi
}
if [[ $project == packages/kuru-delivery ]]; then full_suite; fi
# Only narrow a non-Rust change when it is a single modified text
# snapshot with one literal reader, a test module in this package.
extra=
inputs=$(git diff --name-status --no-ext-diff --no-renames "$base" "$head" -- \
    .cargo rust-toolchain.toml "$project" ":(exclude)$project/*.rs")
if [[ -n $inputs ]]; then
    [[ $inputs == M$'\t'"$project/"* ]] || full_suite
    path=${inputs#*"$project/"}
    [[ $path =~ ^src/([a-zA-Z0-9_-]+/)*[a-zA-Z0-9_-]+[.]txt$ ]] || full_suite
    status=0
    reader=$(git grep -lF --no-textconv -e "${path##*/}" "$head" -- ':!*.md' ':!openspec') || status=$?
    if ((status > 1)); then exit "$status"; fi
    [[ $reader == "$head:$project/"* ]] || full_suite
    module=${reader#"$head:$project/"}
    [[ $module =~ ^src/([a-zA-Z0-9_-]+/)*([a-zA-Z0-9_]+_)?tests[.]rs$ ]] || full_suite
    source=$(git cat-file blob "$reader")
    [[ $source == *'env!("CARGO_MANIFEST_DIR")'* && $source == *".join(\"$path\")"* ]] || full_suite
    extra=$(awk -v inventory=1 -f "$(dirname "$0")/pr-impact.awk" <<< "$source")
    [[ -n $extra ]] || full_suite
fi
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
    if [[ -z $owners ]] || grep -Fxq "$project" <<< "$owners"; then full_suite; fi
fi
local_names=$(bash "$impact" "$base" "$head" "$project")
if [[ -z $local_names ]]; then full_if_changed "$base" "$head" -- "$project"; fi
if [[ $mode == --count ]]; then
    # The planner supplies the workspace walk on stdin. CI execution
    # always recalculates it from the two checked trees.
    reach=$(cat)
else
    reach=$(bash "$impact" "$base" "$head")
fi
consumers=$(awk -v p="$project" '$1 == p { print $2 }' <<< "$reach")
names=$(printf '%s\n' "$local_names" "$consumers" "$extra" | sed '/^$/d' | sort -u)
if [[ -z $names ]]; then full_suite; fi
# Windows mise tasks can pass through cmd.exe. Leave room for the
# launcher and Cargo arguments. Validated names are ASCII, one byte each.
limit=6144
while IFS= read -r name; do
    [[ $name =~ ^[a-zA-Z_][a-zA-Z0-9_]*$ ]] || exit 2
    if (( ${#name} > limit )); then full_suite; fi
done <<< "$names"

if [[ $mode == --count ]]; then
    wc -l <<< "$names"
    exit 0
fi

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

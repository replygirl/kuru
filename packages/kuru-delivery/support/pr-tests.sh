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
full_if_changed "$base" "$head" -- Cargo.toml Cargo.lock .cargo rust-toolchain.toml \
    "$project" ":(exclude)$project/*.rs"
full_if_changed "$base" "$head" -- "$project/build.rs" "$project/tests/fixtures"
full_if_changed --diff-filter=D "$base" "$head" -- "$project"

# Keep pathnames out of the parser. Read the proposed tree, never ambient
# worktree contents. Nonzero Git and awk errors must stop the gate.
scratch=$(mktemp -d)
trap 'rm -f "$scratch/diff" "$scratch/source" "$scratch/output"; rmdir "$scratch"' EXIT
git diff --no-ext-diff --no-textconv --no-color --no-renames -W -U4 \
    "$base" "$head" -- "$project/*.rs" > "$scratch/diff"
git grep -h --no-color --no-textconv -e '' "$head" -- "$project/*.rs" > "$scratch/source" || {
    status=$?
    if (( status != 1 )); then exit "$status"; fi
}
names=$(awk -f "$(dirname "$0")/pr-impact.awk" "$scratch/diff" "$scratch/source" | sort -u)
if [[ -z $names ]]; then mise run "$task"; exit; fi
filters=()
while IFS= read -r name; do
    [[ $name =~ ^[a-zA-Z_][a-zA-Z0-9_]*$ ]] || exit 2
    filters+=("$name")
done <<< "$names"
if (( ${#filters[@]} > 128 )); then mise run "$task"; exit; fi

# An ignored or platform-specific case may be absent on Ubuntu. Require
# observed execution. pipefail propagates a test failure before any fallback.
printf 'Testing %s with filters %s\n' "$project" "${filters[*]}"
output="$scratch/output"
mise run "$task" -- -- "${filters[@]}" 2>&1 | tee "$output"
if ! grep -Eq 'test result: ok\. [1-9][0-9]* passed' "$output"; then
    echo 'No runnable test matched. Running the full package.'
    mise run "$task"
fi

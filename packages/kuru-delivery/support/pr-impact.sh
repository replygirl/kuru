#!/usr/bin/env bash
# With a package, return its affected tests. Without one, trace library
# changes through workspace callers and return pairs of package and test.
# With --cargo, return full-suite owners of dependency additions. Empty
# output tells the caller to use all owners of a shared Cargo change.
# "none" indicates an edit to root manifest comments or blank lines only.
set -euo pipefail
export LC_ALL=C
base=${1:?expected base}
head=${2:?expected head}
project=${3:-}
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT

source_files() {
    local status=0
    local options=(-h) paths=("$1/*.rs")
    if [[ $3 == --line-number ]]; then
        options=(--heading)
        paths+=("$1/Cargo.toml")
    fi
    git grep "${options[@]}" "$3" --no-color --no-textconv -e '' "$head" -- "${paths[@]}" > "$2" || status=$?
    if ((status > 1)); then exit "$status"; fi
}

parser=$(dirname "$0")/pr-impact.awk
diff_files() {
    git diff --no-ext-diff --no-textconv --no-color --no-renames -W -U4 \
        "$base" "$head" -- "$1" > "$2"
}
if [[ -n $project && $project != --cargo ]]; then
    diff_files "$project/*.rs" "$scratch/diff"
    if [[ ! -s $scratch/diff ]]; then exit 0; fi
    source_files "$project" "$scratch/source" --line-number
    awk -f "$parser" "$scratch/diff" "$scratch/source" > "$scratch/matches"
    # No matches means the caller runs the full package. Only widen an
    # existing filter. Separate integration targets commonly reuse names.
    if [[ ! -s $scratch/matches ]]; then exit 0; fi
    git diff --no-ext-diff --no-renames --name-only -z --diff-filter=AM \
        "$base" "$head" -- "$project/tests/*.rs" > "$scratch/targets"
    while IFS= read -r -d '' path; do
        diff_files ":(literal)$path" "$scratch/diff"
        git cat-file blob "$head:$path" > "$scratch/source"
        awk -v integration=1 -f "$parser" "$scratch/diff" "$scratch/source" >> "$scratch/matches"
    done < "$scratch/targets"
    sort -u "$scratch/matches"
    exit
fi

# Source inspections may span apps and libraries. Group inputs by
# validated manifest paths from the proposed tree, keeping arbitrary
# tracked file names out of the parser and workflow outputs.
if [[ $project == --cargo ]]; then
    # A missing file or an unrecognized change keeps the broad fallback.
    git ls-tree --name-only "$head" -- Cargo.lock Cargo.toml > "$scratch/roots"
    if [[ $(wc -l < "$scratch/roots") -ne 2 ]]; then exit; fi
    git diff --no-ext-diff --no-textconv --no-color --no-renames --no-prefix -U0 \
        "$base" "$head" -- Cargo.lock Cargo.toml > "$scratch/diff"
    git diff --name-only --no-ext-diff --no-renames "$base" "$head" -- '*/Cargo.toml' > "$scratch/changed"
    git show "$head:Cargo.lock" > "$scratch/Cargo.lock"
    git show "$head:Cargo.toml" > "$scratch/Cargo.toml"
else
    status=0
    git diff --quiet --no-ext-diff "$base" "$head" -- 'packages/*/src/*.rs' 'apps/*/src/*.rs' || status=$?
    if ((status != 1)); then exit "$status"; fi
fi
git ls-tree --name-only -r "$head" -- apps packages > "$scratch/tree"
inputs=()
while IFS= read -r manifest; do
    [[ $manifest =~ ^(apps|packages)/[a-z0-9-]+/Cargo[.]toml$ ]] || continue
    owner=${manifest%/Cargo.toml}
    dir=$scratch/$owner
    mkdir -p "$dir"
    git show "$head:$manifest" > "$dir/manifest"
    if [[ $project == --cargo ]]; then inputs+=("$dir/manifest"); continue; fi
    source_files "$owner" "$dir/source" --no-line-number
    inputs+=("$dir/manifest" "$dir/source")
    if [[ $owner == packages/* ]]; then
        diff_files "$owner/src/*.rs" "$dir/diff"
        inputs+=("$dir/diff")
    fi
done < "$scratch/tree"
if [[ $project == --cargo ]]; then
    awk -f "$(dirname "$0")/pr-cargo.awk" "$scratch/diff" "$scratch/changed" \
        "${inputs[@]}" "$scratch/Cargo.toml" "$scratch/Cargo.lock"
elif ((${#inputs[@]})); then
    awk -v workspace=1 -f "$parser" "${inputs[@]}"
fi

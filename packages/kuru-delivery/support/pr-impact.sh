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
    # Only a stable, unambiguous library root can narrow test-only labels.
    : > "$scratch/root"
    roots=$(git ls-tree --name-only "$head" -- "$project/src/lib.rs" "$project/src/main.rs")
    if [[ $roots == "$project/src/lib.rs" ]] &&
        git diff --quiet --no-ext-diff "$base" "$head" -- "$project/src/lib.rs"; then
        git cat-file blob "$head:$project/src/lib.rs" > "$scratch/root"
    fi
    awk -f "$parser" "$scratch/root" "$scratch/diff" "$scratch/source" > "$scratch/matches"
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
# Explicit test module paths can cross a package boundary without a
# Cargo dependency. Resolve declarations in the proposed tree only. Keep
# the usual per-symbol selection within the owning package.
test_imports() {
    git diff --name-only --no-renames --no-ext-diff "$base" "$head" -- \
        'apps/*.rs' 'packages/*.rs' > "$scratch/edits"
    if [[ ! -s $scratch/edits ]]; then return; fi
    local status=0 target
    git grep --no-textconv -E '^[[:space:]]*#\[path *= *"[a-zA-Z0-9_./-]+[.]rs"\]' "$head" -- \
        'apps/*/tests/*.rs' 'packages/*/tests/*.rs' > "$scratch/paths" || status=$?
    if ((status > 1)); then exit "$status"; fi
    awk '
        FILENAME == ARGV[1] { seen[$0] = 1; queue[++n] = $0; next }
        {
            sub(/^[^:]+:/, "")
            split($0, fields, ":")
            file = fields[1]
            if (file !~ /^(apps|packages)\/[a-z0-9-]+\/tests\/[a-zA-Z0-9_\/-]+[.]rs$/) next
            split(fields[2], attr, "\"")
            dir = file
            sub(/[^\/]+$/, "", dir)
            path = attr[2]
            while (sub(/^[.][.]\//, "", path)) sub(/[^\/]+\/$/, "", dir)
            source = dir path
            users[source] = users[source] " " file
            owner = substr(file, 1, index(file, "/tests/"))
            if (file ~ /\/tests\/[^\/]+[.]rs$/ && index(source, owner) != 1)
                external[source, file] = 1
        }
        END {
            for (i = 1; i <= n; i++) {
                count = split(users[queue[i]], paths, " ")
                for (j = 1; j <= count; j++) {
                    file = paths[j]
                    if ((queue[i], file) in external) found[file] = 1
                    if (!seen[file]++) queue[++n] = file
                }
            }
            for (file in found) print file
        }
    ' "$scratch/edits" "$scratch/paths" > "$scratch/consumers"
    while IFS= read -r target; do
        git cat-file blob "$head:$target" |
            awk -v inventory=1 -f "$parser" |
            awk -v owner="${target%/tests/*}" '{ print owner, $1 }'
    done < "$scratch/consumers"
}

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
    test_imports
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

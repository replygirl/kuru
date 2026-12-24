# Only narrow member manifests and additions to Cargo's v4 lock. Read the tree
# and exact insertion coordinates. Empty means use the whole workspace.
# "none" is reserved for edits to whole comments or blank lines in Cargo.toml.
function mark(pkg) {
    if (!(pkg in affected)) {
        affected[pkg] = 1
        queue[++tail] = pkg
    }
}
FNR == 1 {
    n = split(FILENAME, path, "/")
    file = path[n]
    section = ""
}
file == "diff" {
    shared = 1
    if ($1 == "diff") {
        input = $NF
        if (input != "Cargo.toml") substantive = 1
        hunk = 0
    }
    if ($1 == "@@") {
        # Adding a second version of a crate makes Cargo qualify a
        # previously bare edge. Still mark the entire consuming package.
        qualify = input == "Cargo.lock" && $2 ~ /^-[0-9]+$/ && $3 ~ /^[+][0-9]+$/
        if (!qualify && $2 !~ /^-[0-9]+,0$/) broad = 1
        row = substr($3, 2) + 0
        hunk = 1
    }
    if (hunk && /^[+-]/) {
        if (/^[+-][[:space:]]*(#|$)/) comments = 1
        else substantive = 1
        if (/^-/) old_edge = $0
        if (/^[+]/) {
            if (qualify && (!/^[+] "[a-zA-Z0-9_-]+ [0-9]+[.][0-9]+[.][0-9]+",$/ ||
                old_edge != "- " $2 "\",")) broad = 1
            added[input, row++] = 1
        }
    }
    next
}
file == "changed" { substantive = 1; modified[$0] = 1; next }
file == "manifest" {
    if (FNR == 1) manifests++
    if (/^\[/) section = $0
    if (section == "[package]" && /^name *= *["'][a-z0-9-]+["'] *$/) {
        split($0, parts, /["']/)
        owner[parts[2]] = path[n-2] "/" path[n-1]
        manifest = owner[parts[2]] "/Cargo.toml"
        if (manifest in modified) {
            mark(parts[2])
            delete modified[manifest]
        }
    }
    next
}
file == "Cargo.toml" {
    if (/^\[/) section = $0
    # A leading # can be part of a multiline string.
    if (/"""|'''/) substantive = 1
    inserted = (file, FNR) in added
    if (features) {
        if (!inserted) broad = 1
        if (/^\] [}]$/) features = 0
        else if (!/^  "[a-zA-Z0-9_+.-]+",$/) broad = 1
    } else if (inserted) {
        if (section != "[workspace.dependencies]") broad = 1
        else if (/^[a-zA-Z0-9_-]+ = [{] version = "=[^"]+", default-features = false, features = \[$/) features = 1
        else if (!/^(#|$|[a-zA-Z0-9_-]+ *= *("[^"]+"|[{].*[}]) *$)/) broad = 1
    }
    next
}
file == "Cargo.lock" {
    inserted = (file, FNR) in added
    if (/^version = 4$/) v4 = 1
    if (/^\[\[package\]\]$/) { pkg = ""; fresh = inserted; in_list = 0 }
    if (/^name = "/) {
        split($0, parts, /"/)
        pkg = parts[2]
        if (pkg in owner) {
            if (found[pkg]++ || fresh) broad = 1
            matched++
        }
    }
    if (/^dependencies = \[$/) { in_list = 1; next }
    if (in_list && /^\]$/) { in_list = 0; next }
    if (inserted && !fresh && $0 != "") {
        if (!pkg || !in_list || !/^ "[^"]+",$/) broad = 1
        else { mark(pkg); direct = 1 }
    }
    # Follow pinned dependencies too. Multiple versions of a crate share
    # a name, so all their consumers stay in scope.
    if (pkg && /^ "/) {
        split($0, parts, /"/)
        split(parts[2], words, / /)
        users[words[1]] = users[words[1]] " " pkg
    }
}
END {
    # A changed member manifest can alter enabled features even when
    # Cargo.lock stays identical. Every changed member must be identified.
    for (manifest in modified) exit
    if (!v4 || matched != manifests) exit
    if (comments && !substantive) { print "none"; exit }
    if (broad || features || (shared && !direct)) exit
    for (i = 1; i <= tail; ++i) {
        pkg = queue[i]
        if (pkg in owner) print owner[pkg]
        count = split(users[pkg], deps, " ")
        for (j = 1; j <= count; ++j) mark(deps[j])
    }
}

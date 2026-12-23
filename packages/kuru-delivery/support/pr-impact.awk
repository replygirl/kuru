# First input is Git's expanded diff. The second is the package's Rust source
# at the proposed tree, including integration tests. Walk references backwards
# from edited declarations to tests. Resolve calls by name within the owner.
function reset_scope() {
    name = ""; annotated = 0; changed_attr = 0
}
function mark(symbol) {
    if (!(symbol in affected)) {
        affected[symbol] = 1
        queue[++tail] = symbol
    }
}
function scan(line, edited,    id, token, rest) {
    if (line ~ /^ *#\[(tokio::)?test(\(|\])/) {
        reset_scope()
        annotated = 1
        changed_attr = edited
        return
    }
    if (line ~ /^ *(pub(\([^)]*\))? +)?((const|async|unsafe) +)*fn +[A-Za-z_][A-Za-z0-9_]*[<( ]/) {
        indent = match(line, /[^ ]/) - 1
        id = line
        sub(/^.*fn +/, "", id)
        sub(/[^A-Za-z0-9_].*/, "", id)
        name = id
        if (!diff) declarations[name]++
        if (annotated) {
            tests[id] = 1
            if (changed_attr) mark(id)
        }
        annotated = changed_attr = 0
    } else if (!name && edited && line ~ /^ *(pub(\([^)]*\))? +)?(enum|struct|type|trait|const|static) +[A-Za-z_]/) {
        id = line
        sub(/^ *(pub(\([^)]*\))? +)?[a-z]+ +/, "", id)
        sub(/[^A-Za-z0-9_].*/, "", id)
        mark(id)
    }
    if (name && edited) mark(name)
    if (name && !diff) {
        # Match calls, type names and constants. Local variable names alone
        # (e.g. a binding named "open") are not evidence of a call.
        rest = line
        while (match(rest, /[A-Za-z_][A-Za-z0-9_]* *(\(|::<)|[A-Z][A-Za-z0-9_]*/)) {
            token = substr(rest, RSTART, RLENGTH)
            rest = substr(rest, RSTART + RLENGTH)
            sub(/ *(\(|::<)$/, "", token)
            if (token != "" && token != name && !seen[token, name]++)
                callers[token] = callers[token] " " name
        }
    }
    if (name && ((line ~ /^ *}/ && match(line, /}/) - 1 == indent) ||
                 (line ~ /fn .*{.*} *$/))) reset_scope()
}
BEGIN { diff = 1 }
FILENAME != ARGV[1] {
    if (diff) { diff = 0; reset_scope() }
    scan($0, 0)
    next
}
/^(@@|diff --git)/ { reset_scope(); next }
/^(--- |[+][+][+] )/ { next }
/^-/ {
    if (substr($0, 2) ~ /^ *#\[(tokio::)?test(\(|\])/) removed = 1
    if (removed && $0 ~ /^- *(async +)?fn +/) {
        old = $0
        sub(/^.*fn +/, "", old)
        sub(/[^A-Za-z0-9_].*/, "", old)
        previous[old] = 1
        removed = 0
    }
    if (name) mark(name)
    next
}
/^[+ ]/ { scan(substr($0, 2), substr($0, 1, 1) == "+") }
END {
    for (old in previous) if (!(old in tests)) exit
    for (head = 1; head <= tail; ++head) {
        symbol = queue[head]
        if (symbol in tests) { print symbol; continue }
        if (declarations[symbol] > 1) continue
        count = split(callers[symbol], refs, " ")
        for (j = 1; j <= count; ++j) mark(refs[j])
    }
}

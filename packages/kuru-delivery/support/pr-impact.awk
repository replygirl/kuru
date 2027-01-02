# Walk from edited Rust declarations to tests, qualifying symbols by
# package. Only public names can cross a Cargo dependency edge.
function reset_scope() {
    name = ""; arm = ""; annotated = 0; changed_attr = 0; data = 0; wrapped = ""; depth = 0
    qualified = private_labels = ""
}
# A local fn can precede the first read or call in its parent. Restore
# the outer declaration after its nested helper, including one-line bodies.
function end_scope() {
    if (!depth) {
        reset_scope()
        return
    }
    name = parent_name[depth]
    indent = parent_indent[depth]
    arm = parent_arm[depth--]
    wrapped = ""
}
function mark(symbol) {
    if (!(symbol in affected)) {
        affected[symbol] = 1
        queue[++tail] = symbol
    }
}
# Keep a second set of edges for same-directory unit tests. These can
# widen an existing selection when a shared name stops the package walk.
function location(file,    dirs) {
    label_scope = ""
    if (file ~ /^src\//) {
        split(file, dirs, "/")
        sub(/[.]rs$/, "", dirs[2])
        if (dirs[2] in test_module) label_scope = dirs[2] SUBSEP
    }
    source_file = file
    module_file = file
    sub(/\/mod[.]rs$/, ".rs", module_file)
    module_path = "?" module_file SUBSEP
    sub(/^.*\//, "", module_file)
    sub(/[^\/]+$/, "", file)
    directory = "?" file
    scope = directory SUBSEP
}
function mark_edit(    child) {
    # A top-level function cannot be a receiver method. An indented
    # declaration might be one, including when its signature wraps.
    if (depth ? parent_indent[1] : indent) possible_method[name] = 1
    else {
        free_edit[name] = 1
        if (test_unit && !data) edited_helper[module_file, name] = 1
        if (!workspace && !integration && !test_unit && !data && !depth)
            local_symbol[module_path name] = name
    }
    if (!workspace && !integration && !test_unit && indent && !depth && !data) {
        touched[scope] = 1
        # A child of store.rs can live in store/tests.rs. The mod.rs
        # layout already shares the child's directory.
        child = source_file
        if (child !~ /\/mod[.]rs$/ && sub(/[.]rs$/, "/", child))
            parent_scope["?" child SUBSEP] = scope
        local_edit[source_file, name] = 1
        local_symbol[scope name] = name
    }
    if (arm) mark(arm)
    if (qualified) mark(qualified)
    mark(name)
}
function reference(id, form,    symbol) {
    # An untyped method in another executable (e.g. args.first()) does
    # not identify the edited library method. Keep explicit paths.
    if (fixture && form == ".") return
    symbol = owner SUBSEP id
    edge(symbol, name, form)
    # Integration helpers can reach public functions through bare calls.
    # In edited source files, also follow method calls to a local helper
    # that reads a changed type or constant. Namesakes elsewhere stay out.
    if (unit && (test_unit ? form == "!" : edited_source && form != "") && id ~ /^[a-z_]/) {
        edge(unit SUBSEP symbol, (name in tests) ? name : unit SUBSEP name, "")
        if (test_unit && symbol in public_fn) entry[unit, symbol] = symbol
    }
    if (edited_source && id ~ /^[A-Z]/ && (symbol in affected))
        local_symbol[unit SUBSEP name] = name
    if (arm) edge(symbol, arm, form)
    if (qualified && symbol != name) edge(symbol, qualified, form)
    if (fixture && !arm) edge(symbol, fixture, form)
}
function edge(symbol, caller, form) {
    if (has_labels && unit && caller in tests)
        test_in_file[unit, symbol] = test_in_file[unit, symbol] " " caller
    if (symbol != caller && !seen[symbol, caller, form]++)
        callers[symbol] = callers[symbol] " " form caller
}
# A Rust match arm like FileCommand::ReadBack may be the only link
# between a library call and a client that runs .args(["file", "read-back"]).
# Give the arm an internal name and stop at the next sibling or closing brace.
function command_scope(line,    width, token, words) {
    width = match(line, /[^ ]/) - 1
    if (arm && width >= 0 && width <= arm_indent && line !~ /^ *} *=>/) arm = ""
    # The same fixture can launch itself with another literal mode.
    if (fixture && line ~ /^ *"[a-z][a-z0-9_-]*" *=>/) {
        split(line, words, /"/)
        arm = owner SUBSEP "#" words[2]
        arm_indent = width
        handles[arm] = fixture
    } else if (binaries && index(line, "\"")) {
        token = line
        while (match(token, /"[a-z][a-z0-9_-]*"/)) {
            reference("#" substr(token, RSTART + 1, RLENGTH - 2), "")
            token = substr(token, RSTART + RLENGTH)
        }
    }
    if (match(line, /^ *[A-Z][A-Za-z0-9_]*Command::[A-Z][A-Za-z0-9_]*/)) {
        token = substr(line, 1, RLENGTH)
        gsub(/[ _]/, "", token)
        sub(/Command::/, "/", token)
        arm = owner SUBSEP "@" tolower(token)
        arm_indent = width
    }
    if (!diff && match(line, /[.]args\(\[ *"[a-z][a-z0-9-]*", *"[a-z][a-z0-9-]*"/)) {
        split(substr(line, RSTART, RLENGTH), words, /"/)
        token = words[2] "/" words[4]
        gsub(/-/, "", token)
        reference("@" token, "")
    }
}
# An integration test may only see the text displayed by the binary.
# Keep old and new labels from the expanded declaration. All entries
# can affect the order or number of matches, including unchanged ones.
function matches_label(token) {
    return matches_key(token) || (label_scope && matches_key(label_scope token))
}
function matches_key(token,    keys, i, n) {
    if (!(token in tables)) return 0
    n = split(tables[token], keys, " ")
    for (i = 1; i <= n; ++i)
        if (keys[i] in affected) return 1
    return 0
}
# A test may submit a command or check a rendered field in a helper.
# Never join helpers from different source files on their spelling alone.
function label_reader() {
    if (name in tests) uses_label[name] = 1
    else if (unit) helper_reader[unit, name] = 1
}
function labels(line, edited,    token, keys, i, n, choice, counted) {
    # A formatter may reorder fields while leaving status words unchanged.
    # Bare nouns such as "turn" are common elsewhere in Rust. An inline
    # pair of alternatives counts only with a rendered decimal prefix.
    choice = diff && !data
    if (choice) {
        counted = match(line, /[{] *"[^"\\]+" *[}] *else *[{] *"[^"\\]+" *[}]/)
        if (counted || match(line, /=> *"[^"\\]+"/)) {
            line = substr(line, RSTART, RLENGTH)
        } else if (edited && !test_unit && line !~ /^ *\/\//) {
            # Only match multiword labels on the edited lines. Slash-only
            # values in calls may be RPC methods with their own trace.
            choice = 0
        } else return
    }
    while (match(line, /"[^"\\]+"/)) {
        token = substr(line, RSTART + 1, RLENGTH - 2)
        line = substr(line, RSTART + RLENGTH)
        if (diff) {
            if (length(token) < (choice ? 4 : 5)) continue
            if (!choice && (data ? token !~ /[ \/]/ : token !~ /[^ ] +[^ ]/)) continue
            if (counted) {
                counts = 1
                token = SUBSEP token
            }
            if (choice) choices[token] = 1
            if (private_labels && choice && !counted && !index(token, " "))
                token = private_labels token
            has_labels = 1
            if (!listed[token, name]++) tables[token] = tables[token] " " name
        } else {
            if (matches_label(token)) label_reader()
            if (!index(token, " ")) continue
            n = split(token, keys, / +[^[:alnum:]_ ]+ +/)
            for (i = 1; i <= n; ++i) {
                if (keys[i] in choices && matches_label(keys[i])) label_reader()
                if (counts && sub(/^[0-9]+ +/, "", keys[i]) && matches_label(SUBSEP keys[i])) label_reader()
            }
        }
    }
}
# A captured JSON-RPC exchange can be the only link between a client
# and a test. Collect changed literal values from both sides of the diff.
# A test must actually name the method in a request object.
function wire_edit(line,    words, i, n) {
    if (name in tests || !index(line, "\"")) return
    n = split(line, words, /"/)
    for (i = 2; i < n; i += 2)
        if (words[i] ~ /^[A-Za-z_][A-Za-z0-9_.\/-]*$/)
            literal[owner, words[i]] = 1
}
function wire_assertion(line,    fields) {
    while (match(line, /"method" *: *"[A-Za-z_][A-Za-z0-9_.\/-]*"/)) {
        split(substr(line, RSTART, RLENGTH), fields, /"/)
        observes[name, fields[4]] = 1
        line = substr(line, RSTART + RLENGTH)
    }
}
# The sole argument to these adapters is callable. Do not interpret
# arbitrary bindings such as check(decode) as calls to a function decode.
function callback(rest,    id) {
    if (!match(rest, /^ *([A-Za-z_][A-Za-z0-9_]*::)*[A-Za-z_][A-Za-z0-9_]* *,? *[)]/)) return
    id = substr(rest, 1, RLENGTH)
    sub(/^ *|^.*::/, "", id)
    sub(/[^A-Za-z0-9_].*/, "", id)
    reference(id, "")
}
# Derives can observe an entire struct or enum through a single reference
# to its outer type. Follow types in named fields, including generic arguments.
function field_types(line,    id, child) {
    if (match(line, /^(pub(\([^)]*\))? +)?(enum|struct) +[A-Za-z_][A-Za-z0-9_]*.*[{] *$/)) {
        sub(/^(pub(\([^)]*\))? +)?(enum|struct) +/, "", line)
        sub(/[^A-Za-z0-9_].*/, "", line)
        container = owner SUBSEP line
    } else if (line ~ /^[^ ]/) {
        container = ""
    } else if (container && sub(/^ +(pub(\([^)]*\))? +)?[a-z_][A-Za-z0-9_]* *: +/, "", line)) {
        sub(/\/\/.*/, "", line)
        while (match(line, /[A-Za-z_][A-Za-z0-9_]*/)) {
            id = substr(line, RSTART, RLENGTH)
            line = substr(line, RSTART + RLENGTH)
            if (id !~ /^[A-Z]/) continue
            child = owner SUBSEP id
            # Keep containment separate from ordinary calls. A function
            # reading an unrelated field does not inspect this type's tree.
            member[child] = 1
            edge("~" child, "~" container, "")
        }
    }
}
# Only an explicit self parameter proves a method. A nested function or
# a wrapped signature we cannot read keeps all possible callers.
function check_receiver(symbol, args) {
    if (args ~ /^ *(& *)?(mut +)?self *[,:)]/) method[symbol]++
}
function scan(line, edited,    id, token, rest, before, form, on_self, callee, sibling) {
    # Keep an additional path through Type::method, even if a second
    # fixture defines a method with the same name in a different file.
    if (test_unit && line ~ /^[^ ]/) {
        implementation = ""
        if (line ~ /^impl +[A-Z][A-Za-z0-9_]* *[{]/) {
            implementation = line
            sub(/^impl +/, "", implementation)
            sub(/ *[{].*/, "", implementation)
        }
    }
    if (wrapped) {
        check_receiver(wrapped, line)
        wrapped = ""
    }
    if (line ~ /^ *#\[(tokio::)?test(\(|\])/) {
        reset_scope()
        annotated = 1
        changed_attr = edited
        return
    }
    if (line ~ /^ *(pub(\([^)]*\))? +)?((const|async|unsafe) +)*fn +[A-Za-z_][A-Za-z0-9_]*[<( ]/) {
        if (name && !data && match(line, /[^ ]/) - 1 > indent) {
            parent_name[++depth] = name
            parent_indent[depth] = indent
            parent_arm[depth] = arm
            arm = ""
        }
        indent = match(line, /[^ ]/) - 1
        id = line
        sub(/^.*fn +/, "", id)
        sub(/[^A-Za-z0-9_].*/, "", id)
        # A local function is visible only within its enclosing block.
        # Treat its dependencies as reads by the parent. Otherwise a
        # test's inner query() can reach every SQL query in the package.
        name = depth ? parent_name[depth] : owner SUBSEP id
        if (!depth) private_labels = line ~ /^(async +)?fn +/ ? label_scope : ""
        if (test_unit && !depth && implementation) qualified = owner SUBSEP implementation "::" id
        if (depth) encloses[name] = 1
        data = 0
        if (!diff && !depth) {
            declarations[name]++
            if (indent == 0) standalone[name]++
            else if (line ~ /[(] *$/) wrapped = name
            else check_receiver(name, substr(line, index(line, "(") + 1))
            if (line ~ /^ *pub +/) exported[name] = 1
            if (unit && !indent) {
                if (test_unit) defined_here[unit, name] = 1
                else if (line ~ /^pub +/) public_fn[name] = 1
            }
        }
        if (annotated) {
            tests[name] = 1
            if (changed_attr) mark_edit()
        }
        annotated = changed_attr = 0
    } else if (!name && line ~ /^ *(pub(\([^)]*\))? +)?(enum|struct|type|trait|const|static) +[A-Za-z_]/) {
        id = line
        sub(/^ *(pub(\([^)]*\))? +)?[a-z]+ +/, "", id)
        sub(/[^A-Za-z0-9_].*/, "", id)
        if (line ~ /^ *pub +/) exported[owner, id] = 1
        # With -W the header can be unchanged context above a changed
        # field, variant or initializer. Keep that scope through its end.
        if (diff) {
            name = owner SUBSEP id
            indent = match(line, /[^ ]/) - 1
            data = 1
        }
    }
    if (!workspace && index(line, "\"")) {
        if (data) labels(line)
        else if (diff) {
            if (name && !(name in tests) && (edited || index(line, "=>") || index(line, "else")))
                labels(line, edited)
        } else if (has_labels && name) labels(line)
    }
    if (name && (arm || (binaries && index(line, "\"")) || index(line, "Command::") || index(line, ".args([")))
        command_scope(line)
    if (edited) wire_edit(line)
    if (name && edited) mark_edit()
    if (name && !diff) {
        if (match(line, /"CARGO_BIN_EXE_[A-Za-z0-9_-]+"/))
            reference(substr(line, RSTART + 1, RLENGTH - 2), "")
        # A fixture may pass a function to catch_unwind on its own line.
        if (fixture && match(line, /::[a-z_][a-z_0-9]*, *$/)) {
            id = substr(line, RSTART + 2)
            sub(/,.*/, "", id)
            reference(id, "")
        }
        if (name in tests && index(line, "\"method\"")) wire_assertion(line)
        # Source inspections often hide the filesystem walk in a helper.
        # Require both a crate root and a source path. Only follow a reader
        # across crates when it also walks up to the workspace groups.
        if (index(line, "\"")) {
            if (index(line, "env!(\"CARGO_MANIFEST_DIR\")")) has_root[name] = 1
            if (line ~ /"(src|tests)(\/[^"]*[.]rs)?"/) reads_tree[name] = 1
            if (index(line, "\"../..\"")) workspace_root[name] = 1
            if (line ~ /"(apps|packages)"/) groups[name] = 1
        }
        # Match calls, type names and constants. Local variable names alone
        # (e.g. a binding named "open") are not evidence of a call.
        rest = line
        while (match(rest, /[A-Za-z_][A-Za-z0-9_]* *(\(|::<)|[A-Z][A-Za-z0-9_]*/)) {
            # Keep qualified paths (Reader::unpack) ambiguous. A bare
            # call cannot invoke a method requiring self.
            before = RSTART > 1 ? substr(rest, RSTART - 1, 1) : ""
            form = before == "." ? "." : before == ":" ? "" : "!"
            on_self = form == "." && scope in touched && \
                substr(rest, 1, RSTART - 1) ~ /(^|[^A-Za-z0-9_])self[.]$/
            token = substr(rest, RSTART, RLENGTH)
            sub(/ *(\(|::<)$/, "", token)
            # In a unit test, holdout::cases() identifies a sibling even
            # if several modules define cases. Keep longer paths separate.
            if (form == "" && !workspace && !test_unit && name in tests &&
                RSTART > 3 && substr(rest, RSTART - 2, 2) == "::") {
                sibling = substr(rest, 1, RSTART - 3)
                sub(/^.*[^A-Za-z0-9_:]/, "", sibling)
                sub(/^super::/, "", sibling)
                callee = directory sibling ".rs" SUBSEP owner SUBSEP token
                if (callee in local_symbol) edge(callee, name, "")
            }
            rest = substr(rest, RSTART + RLENGTH)
            reference(token, form)
            if (form == "." && name in tests && scope in parent_scope)
                edge(parent_scope[scope] owner SUBSEP token, name, "")
            if (form == "." && scope in touched) {
                callee = owner SUBSEP token
                if (name in tests) edge(scope callee, name, "")
                # Keep the caller of self.method() local to the edited file.
                if (on_self && (source_file, callee) in local_edit)
                    edge(scope callee, scope name, "")
            }
            if (test_unit && token ~ /^[A-Z]/ && match(rest, /^::[A-Za-z_][A-Za-z0-9_]* *[(]/)) {
                id = substr(rest, 1, RLENGTH - 1)
                sub(/ *$/, "", id)
                reference(token id, "")
            }
            if (rest ~ /^::(command|command_for_update|try_parse_from|parse_from) *[(]/)
                edge("~" owner SUBSEP token, name, "")
            if (form == "." && token ~ /^(map|filter_map|flat_map|map_err|filter|find|find_map|any|all|and_then|or_else|for_each|position|take_while|skip_while)$/)
                callback(rest)
            # HTTP fixtures often register a handler by name instead of
            # calling it. A map or header lookup such as .get(key) is not
            # a routing function.
            if (integration && form != "." && token ~ /^(get|post|put|patch|delete|head|options|trace|any)$/)
                callback(rest)
        }
    }
    # A brace at column zero inside a script (e.g. } else { or }"#,)
    # does not by itself end a Rust function. Require a closing line.
    if (name && ((line ~ /^ *} *(\/\/.*)?$/ && match(line, /}/) - 1 == indent) ||
                 (data && line ~ /(;|[{].*[}]) *(\/\/.*)?$/) ||
                 (line ~ /fn .*{.*} *$/))) end_scope()
}
FNR == 1 {
    container = ""
    reset_scope()
    removed = 0
    n = split(FILENAME, path, "/")
    owner = workspace ? path[n-2] "/" path[n-1] : "local"
    diff = path[n] == "diff"
    manifest = path[n] == "manifest"
    root = path[n] == "root"
    edits = path[n] == "edits"
}
edits { changed[$0] = 1; next }
root {
    if (test_attr && /^mod [a-z_][a-z0-9_]*;$/) test_module[substr($2, 1, length($2)-1)] = 1
    test_attr = $0 == "#[cfg(test)]"
    next
}
manifest {
    if (/^\[lib\]|^path *= *["\047]src\//) custom_root[owner] = 1
    # Kuru's internal package names match their directories. Dependencies
    # are inherited as name.workspace or name = { workspace = true, ... }.
    if ($0 ~ /^[a-z0-9-]+([.]workspace)? *=/) {
        dependency = $1
        sub(/[.=].*/, "", dependency)
        imports[owner] = imports[owner] " packages/" dependency
        users["packages/" dependency] = users["packages/" dependency] " " owner
    }
    next
}
# In git grep --heading output the manifest precedes
# tests/ in Git order. Join declared fixture sources to the exact Cargo
# executable variable, without using file names as test filters.
function binary(line,    fields) {
    if (line ~ /^\[/) {
        bin_section = line ~ /^\[\[bin\]\]/
        bin_name = bin_path = ""
    }
    if (!bin_section) return
    split(line, fields, "\"")
    if (line ~ /^name *= *"[A-Za-z0-9_-]+"/) bin_name = fields[2]
    if (line ~ /^path *= *"tests\/[A-Za-z0-9_\/-]+[.]rs"/) bin_path = fields[2]
    if (bin_name && bin_path) {
        executables[bin_path] = owner SUBSEP "CARGO_BIN_EXE_" bin_name
        if (bin_path in edited_file) mark(executables[bin_path])
        binaries = 1
    }
}
# A private #[cfg(test)] child and its descendants are absent from a
# consumer's build. Only trust unchanged declarations at conventional
# library paths. The local walk still sees every edit.
function module_parent(file) {
    test_attr = 0
    if (file == "src/lib.rs") library[owner] = 1
    if (file == "src/main.rs" || file ~ /^src\/bin\//) custom_root[owner] = 1
    if (file !~ /^src\// || (owner "/" file) in changed) return ""
    if (file == "src/lib.rs") return "src/"
    sub(/\/mod[.]rs$/, ".rs", file)
    sub(/[.]rs$/, "/", file)
    return file
}
function test_source(file) {
    if (!library[owner] || custom_root[owner]) return 0
    sub(/[.]rs$/, "", file)
    while (index(file, "/")) {
        if ((owner, file) in private_module) return 1
        sub(/\/[^\/]*$/, "", file)
    }
    return 0
}
function declaration(line,    child) {
    if (/(\[|, *)path *=|include! *\(/) custom_root[owner] = 1
    # Crate visibility shares a test helper with other unit tests only.
    if (test_attr) sub(/^pub\(crate\) /, "", line)
    # Separate cfg(test) and cfg(not(test)) declarations can name the
    # same module. Only a single unambiguous declaration may narrow it.
    if (module_base && match(line, /mod [a-z_][a-z0-9_]*;/)) {
        child = module_base substr(line, RSTART + 4, RLENGTH - 5)
        if (!declared[owner, child]++ && test_attr && RLENGTH == length(line))
            private_module[owner, child] = 1
        else delete private_module[owner, child]
    }
    test_attr = line == "#[cfg(test)]"
}
!diff {
    if (!integration) {
        if (!inventory && $0 !~ /^[0-9]+:/) {
            reset_scope()
            implementation = container = ""
            sub(/^[^:]+:(apps|packages)\/[a-z0-9-]+\//, "")
            location($0)
            cargo = $0 == "Cargo.toml"
            if (workspace) { module_base = module_parent($0); next }
            ++unit
            test_unit = index($0, "tests/") == 1
            if (test_unit) module_count[module_file]++
            edited_source = !test_unit && ($0 in edited_file)
            fixture = executables[$0]
            next
        }
        sub(/^[0-9]+:/, "")
        if (cargo) {
            if (!workspace) binary($0)
            next
        }
        if (workspace && source_file ~ /^src\//) declaration($0)
        # A simple use path can identify a helper despite unrelated free
        # functions with the same name. Require a unique module below.
        if (test_unit && /^use (super|self|crate)::([A-Za-z_][A-Za-z0-9_]*::)+[a-z_][A-Za-z0-9_]*;$/) {
            n = split($2, parts, /::|;/)
            module = parts[n-2] ".rs"
            symbol = owner SUBSEP parts[n-1]
            if ((module, symbol) in edited_helper) helper_import[unit, symbol] = module
        }
    }
    if (container || !name) field_types($0)
    scan($0, 0)
    next
}
/^diff --git / {
    test_unit = !workspace && $3 ~ /^a\/(apps|packages)\/[a-z0-9-]+\/tests\//
    sub(/^a\/(apps|packages)\/[a-z0-9-]+\//, "", $3)
    location($3)
    test_only = workspace && test_source($3)
    edited_file[$3] = 1
}
/^(@@|diff --git)/ { reset_scope(); implementation = ""; next }
/^(--- |[+][+][+] )/ { next }
test_only {
    if (/^[-+]/) wire_edit(substr($0, 2))
    next
}
/^-/ {
    if (substr($0, 2) ~ /^ *#\[(tokio::)?test(\(|\])/) removed = 1
    if (removed && $0 ~ /^- *(async +)?fn +/) {
        old = $0
        sub(/^.*fn +/, "", old)
        sub(/[^A-Za-z0-9_].*/, "", old)
        previous[owner, old] = 1
        removed = 0
    }
    wire_edit(substr($0, 2))
    if (!workspace && name && !(name in tests)) labels(substr($0, 2), 1)
    if (name) mark_edit()
    next
}
/^[+ ]/ { scan(substr($0, 2), substr($0, 1, 1) == "+") }
function walk(head,    symbol, pair, count, j, refs, crates, imported) {
    for (; head <= tail; ++head) {
        symbol = queue[head]
        split(symbol, pair, SUBSEP)
        if (symbol in tests) {
            if (workspace) print pair[1], pair[2]
            else {
                print pair[2]
                filtered = 1
            }
            continue
        }
        # A free function and a method can share a name. Keep a uniquely
        # identified edit in either group without following every new/open.
        # When the enclosing function itself has a common name, keep
        # its potential callers. The inner helper has no separate edges.
        # For a direct edit shared only by receiver methods, keep the
        # union of their callers, including through forwarding methods.
        if (declarations[symbol] > 1 && !(symbol in encloses) &&
            !(possible_method[symbol] && method[symbol] == declarations[symbol]) &&
            !(free_edit[symbol] && standalone[symbol] == 1) &&
            !(possible_method[symbol] && declarations[symbol] - standalone[symbol] == 1)) {
            ambiguous[symbol] = 1
            continue
        }
        count = split(callers[symbol], refs, " ")
        for (j = 1; j <= count; ++j) {
            if (sub(/^[.]/, "", refs[j]) && standalone[symbol] && !possible_method[symbol]) continue
            if (sub(/^!/, "", refs[j]) && standalone[symbol] && method[symbol] &&
                possible_method[symbol] && !free_edit[symbol]) continue
            mark(refs[j])
        }
        if (workspace && exported[symbol]) {
            count = split(users[pair[1]], crates, " ")
            for (j = 1; j <= count; ++j) {
                imported = crates[j] SUBSEP pair[2]
                if (imported in callers || imported in member) mark(imported)
            }
        }
    }
}
END {
    if (inventory) {
        for (symbol in tests) {
            split(symbol, pair, SUBSEP)
            print pair[2]
        }
        exit
    }
    if (!workspace) for (old in previous) if (!(old in tests)) exit
    for (key in handles) if (!(key in callers)) edge(key, handles[key], "")
    walk(1)
    # An empty local result requests the whole package. Only widen a filter
    # after the ordinary caller walk actually found a test.
    if (filtered || workspace) {
        first = tail + 1
        for (key in local_symbol) if (local_symbol[key] in ambiguous) mark(key)
        # A file's own definition shadows an identically named entry point.
        for (key in entry) if (!(key in defined_here) && entry[key] in affected) mark(key)
        for (key in helper_import)
            if (!(key in defined_here) && module_count[helper_import[key]] == 1) mark(key)
        for (child in member) if (child in affected) mark("~" child)
        walk(first)
    }
    # Only add wire assertions. Keep an empty local selection empty so
    # pr-tests still runs the full owner when ordinary tracing failed.
    if (filtered || workspace) for (key in observes) {
        split(key, pair, SUBSEP)
        symbol = pair[1] SUBSEP pair[2]
        if (symbol in affected) continue
        count = split(pair[1] imports[pair[1]], crates, " ")
        for (j = 1; j <= count; ++j) {
            if (!((crates[j], pair[3]) in literal)) continue
            if (workspace) print pair[1], pair[2]
            else print pair[2]
            affected[symbol] = 1
            break
        }
    }
    # Only widen an existing local filter. A source reader must never
    # suppress the normal full-owner fallback on a missed production edit.
    if (filtered || workspace) {
        first = tail + 1
        for (symbol in has_root) {
            if (!reads_tree[symbol]) continue
            if (workspace && !(workspace_root[symbol] && groups[symbol])) continue
            mark(symbol)
        }
        if (!workspace) for (symbol in uses_label) if (uses_label[symbol]) mark(symbol)
        for (reader in helper_reader) {
            count = split(test_in_file[reader], refs, " ")
            for (j = 1; j <= count; ++j) mark(refs[j])
        }
        walk(first)
    }
}

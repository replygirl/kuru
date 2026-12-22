//! Language families used by the small presentation lexer.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Language {
    Rust,
    Python,
    Script,
    Go,
    Java,
    Kotlin,
    Swift,
    C,
    Cpp,
    CSharp,
    Ruby,
    Php,
    Sql,
    Shell,
    PowerShell,
    Json,
    Yaml,
    Toml,
    Markup,
    Css,
    Markdown,
    Docker,
    Make,
    Diff,
}

use Language::*;

impl Language {
    pub(super) fn named(label: &str) -> Option<Self> {
        // Use the first info word. Avoid allocating for arbitrary model text.
        let name = label.split([',', ' ', '\t']).next()?;
        if name.len() > 24 {
            return None;
        }
        Some(match name.to_ascii_lowercase().as_str() {
            "rust" | "rs" => Rust,
            "python" | "py" | "python3" => Python,
            "javascript" | "js" | "jsx" | "mjs" | "cjs" | "typescript" | "ts" | "tsx" => Script,
            "go" | "golang" => Go,
            "java" => Java,
            "kotlin" | "kt" | "kts" => Kotlin,
            "swift" => Swift,
            "c" | "h" => C,
            "cpp" | "c++" | "cc" | "cxx" | "hpp" => Cpp,
            "csharp" | "c#" | "cs" => CSharp,
            "ruby" | "rb" => Ruby,
            "php" => Php,
            "sql" | "mysql" | "postgresql" => Sql,
            "shell" | "bash" | "zsh" | "sh" | "shellscript" => Shell,
            "powershell" | "pwsh" | "ps1" => PowerShell,
            "json" => Json,
            "yaml" | "yml" => Yaml,
            "toml" => Toml,
            "html" | "htm" | "xml" | "svg" => Markup,
            "css" => Css,
            "markdown" | "md" => Markdown,
            "dockerfile" | "docker" => Docker,
            "makefile" | "make" | "mk" => Make,
            "diff" | "patch" => Diff,
            _ => return None,
        })
    }

    pub(super) fn slash_comments(self) -> bool {
        matches!(
            self,
            Rust | Script | Go | Java | Kotlin | Swift | C | Cpp | CSharp | Php
        )
    }

    pub(super) fn hash_comments(self) -> bool {
        matches!(
            self,
            Python | Ruby | Php | Shell | PowerShell | Yaml | Toml | Docker | Make
        )
    }

    pub(super) fn keyword(self, word: &str) -> bool {
        if self.slash_comments()
            && matches!(
                word,
                "if" | "else"
                    | "for"
                    | "while"
                    | "break"
                    | "continue"
                    | "return"
                    | "true"
                    | "false"
                    | "const"
            )
        {
            return true;
        }
        let words: &[&str] = match self {
            Rust => &[
                "as", "async", "await", "crate", "dyn", "enum", "extern", "fn", "impl", "in",
                "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "self", "static",
                "struct", "super", "trait", "type", "unsafe", "use", "where", "yield",
            ],
            Python => &[
                "and", "as", "assert", "async", "await", "break", "case", "class", "continue",
                "def", "del", "elif", "else", "except", "False", "finally", "for", "from",
                "global", "if", "import", "in", "is", "lambda", "match", "None", "nonlocal", "not",
                "or", "pass", "raise", "return", "True", "try", "while", "with", "yield",
            ],
            Script => &[
                "abstract",
                "as",
                "async",
                "await",
                "case",
                "catch",
                "class",
                "default",
                "delete",
                "enum",
                "export",
                "extends",
                "finally",
                "from",
                "function",
                "implements",
                "import",
                "in",
                "instanceof",
                "interface",
                "let",
                "new",
                "null",
                "of",
                "private",
                "public",
                "static",
                "switch",
                "this",
                "throw",
                "try",
                "type",
                "typeof",
                "undefined",
                "var",
                "void",
                "yield",
            ],
            Go => &[
                "case",
                "chan",
                "default",
                "defer",
                "func",
                "go",
                "import",
                "interface",
                "map",
                "nil",
                "package",
                "range",
                "select",
                "struct",
                "switch",
                "type",
                "var",
            ],
            Java | CSharp => &[
                "abstract",
                "as",
                "async",
                "await",
                "case",
                "catch",
                "class",
                "default",
                "enum",
                "extends",
                "final",
                "finally",
                "implements",
                "import",
                "interface",
                "namespace",
                "new",
                "null",
                "override",
                "package",
                "private",
                "protected",
                "public",
                "record",
                "sealed",
                "static",
                "struct",
                "switch",
                "this",
                "throw",
                "throws",
                "try",
                "using",
                "var",
                "void",
            ],
            Kotlin => &[
                "as",
                "class",
                "data",
                "fun",
                "in",
                "import",
                "interface",
                "is",
                "null",
                "object",
                "override",
                "package",
                "private",
                "public",
                "suspend",
                "this",
                "throw",
                "try",
                "val",
                "var",
                "when",
            ],
            Swift => &[
                "case",
                "class",
                "enum",
                "extension",
                "func",
                "guard",
                "import",
                "in",
                "let",
                "nil",
                "private",
                "protocol",
                "public",
                "self",
                "static",
                "struct",
                "switch",
                "var",
            ],
            C | Cpp => &[
                "auto",
                "case",
                "catch",
                "class",
                "constexpr",
                "default",
                "define",
                "do",
                "enum",
                "extern",
                "include",
                "inline",
                "namespace",
                "new",
                "nullptr",
                "private",
                "public",
                "sizeof",
                "static",
                "struct",
                "switch",
                "template",
                "throw",
                "try",
                "typedef",
                "typename",
                "union",
                "using",
                "void",
            ],
            Ruby => &[
                "begin", "class", "def", "do", "else", "elsif", "end", "false", "for", "if", "in",
                "module", "nil", "require", "rescue", "return", "self", "then", "true", "unless",
                "until", "when", "while", "yield",
            ],
            Php => &[
                "class",
                "echo",
                "foreach",
                "function",
                "include",
                "namespace",
                "new",
                "null",
                "php",
                "private",
                "public",
                "static",
                "use",
            ],
            Sql => &[
                "alter", "and", "as", "asc", "by", "case", "create", "delete", "desc", "distinct",
                "drop", "else", "end", "false", "from", "group", "having", "in", "inner", "insert",
                "into", "is", "join", "left", "like", "limit", "not", "null", "on", "or", "order",
                "outer", "right", "select", "set", "table", "then", "true", "union", "update",
                "values", "when", "where", "with",
            ],
            Shell => &[
                "case", "do", "done", "echo", "elif", "else", "esac", "exit", "export", "fi",
                "for", "function", "if", "in", "local", "printf", "return", "set", "then", "while",
            ],
            PowerShell => &[
                "begin", "break", "catch", "class", "continue", "do", "else", "elseif", "end",
                "for", "foreach", "function", "if", "in", "param", "process", "return", "switch",
                "throw", "try", "while",
            ],
            Json | Yaml | Toml => &["false", "null", "true"],
            Docker => &[
                "add",
                "arg",
                "as",
                "cmd",
                "copy",
                "entrypoint",
                "env",
                "expose",
                "from",
                "healthcheck",
                "label",
                "onbuild",
                "run",
                "shell",
                "stopsignal",
                "user",
                "volume",
                "workdir",
            ],
            Make => &[
                "define", "else", "endef", "endif", "export", "ifdef", "ifeq", "ifndef", "ifneq",
                "include", "override", "unexport",
            ],
            Css => &["import", "important", "media", "supports"],
            Markup | Markdown | Diff => return false,
        };
        if matches!(self, Sql | PowerShell | Docker) {
            words
                .iter()
                .any(|keyword| keyword.eq_ignore_ascii_case(word))
        } else {
            words.contains(&word)
        }
    }
}

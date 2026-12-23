use super::*;

#[test]
fn syntax_multiline_state_and_graphemes_survive_restart() {
    for (label, start, middle, end, kind) in [
        (
            "rust",
            "/* first /* nested",
            "*/ still",
            "*/",
            Token::Comment,
        ),
        ("python", "x = '''first", "second #", "'''", Token::String),
        ("js", "x = `first", "still //", "`", Token::String),
        ("go", "x := `first", "still //", "`", Token::String),
        (
            "rs",
            "let x = br##\"first",
            "still \"# //",
            "\"##",
            Token::String,
        ),
        (
            "swift",
            "let x = \"\"\"first",
            "second",
            "\"\"\"",
            Token::String,
        ),
        ("xml", "<!-- start", "<tag>", "-->", Token::Comment),
        ("powershell", "<# start", "$input", "#>", Token::Comment),
        ("ps1", "@\"first", "second", "\"@", Token::String),
        ("sql", "/* start", "select 'x'", "*/", Token::Comment),
        ("c", "char *s = \"open\\", "next \\", "\"", Token::String),
    ] {
        let mut lexer = Lexer::new(label).unwrap();
        assert_eq!(lexer.line(start).last().unwrap().1, kind, "{label}");
        let mut resumed = lexer;
        assert_eq!(
            resumed.line(middle).collect::<Vec<_>>(),
            [(middle, kind)],
            "{label}"
        );
        assert_eq!(resumed.line(end).collect::<Vec<_>>(), [(end, kind)]);
        assert!(resumed.open.is_none());
    }
    let mut lexer = Lexer::new("rust,ignore").unwrap();
    let text = "let 値: &'static str = \"👨‍👨‍👧‍👦 e\u{301}\";\u{301} m\u{301} += 5 + 🌊;\t// ready";
    let mut cursor = 0;
    let mut boundaries = text.grapheme_indices(true).map(|(i, _)| i);
    for (value, _) in lexer.line(text) {
        assert_eq!(value.as_ptr(), text[cursor..].as_ptr());
        assert!(boundaries.any(|boundary| boundary == cursor), "{cursor}");
        cursor += value.len();
    }
    assert_eq!(cursor, text.len());
    assert!(lexer.open.is_none());
}

#[test]
fn syntax_quotes_protect_comments_and_ordinary_lines_reset() {
    for (language, source, expected) in [
        (
            "ts",
            "\"inside \\\" // string\" // comment",
            "\"inside \\\" // string\"",
        ),
        ("shell", "'x # text' # outside", "'x # text'"),
        ("rust", "'\\'' // char", "'\\''"),
        ("py", "\"unfinished", "\"unfinished"),
        (
            "powershell",
            "\"escaped `\"#text\" # comment",
            "\"escaped `\"#text\"",
        ),
        ("toml", "'literal\\' # trailing", "'literal\\'"),
    ] {
        let mut lexer = Lexer::new(language).unwrap();
        let tokens = lexer.line(source).collect::<Vec<_>>();
        assert_eq!(tokens[0], (expected, Token::String), "{language}");
        if source.len() > expected.len() {
            assert_eq!(tokens.last().unwrap().1, Token::Comment);
        }
        assert!(lexer.open.is_none());
    }
    assert!(Lexer::new(&"x".repeat(90)).is_none());
}

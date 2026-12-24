# Spec Delta

## ADDED Requirements

### Requirement: Highlight labelled conversation fences

The TUI SHALL distinguish keywords, comments, strings and ordinary code in
recognized, bounded fences using its resolved theme. Highlighting MUST use
only the installed executable, preserve source and grapheme layout, and
keep tokenization out of height counting and search. Repainting a viewport
MUST avoid rescanning hidden code throughout a long block. Message content
MUST NOT inject terminal control sequences.

#### Scenario: Language labels

- **WHEN** a user or reply names Rust, Python, JavaScript, TypeScript, JSX, TSX, Go, Java, Kotlin, Swift, C, C++, C#, Ruby, PHP, SQL, shell, PowerShell, JSON, YAML, TOML, HTML, XML, CSS, Markdown, Dockerfile, Makefile or diff
- **THEN** the terminal colors tokens according to the language, accepting common short labels including rs, py, ts, sh and yml.

#### Scenario: Draft and fallback

- **WHEN** a draft has an established opening fence but its closing line is still arriving
- **THEN** the draft uses the same highlighting as a completed block. A missing opening, missing or unknown language, excessive size or unclosed settled block keeps all source readable without token colors.

#### Scenario: Multiline context after navigation

- **WHEN** the viewport starts inside a continued string or comment after paging, search, scroll or resize
- **THEN** its colors match a fresh drawing from the opening fence. Color settings leave text, wrapping, row heights, anchors, search and exported bytes unchanged.

#### Scenario: Terminal capabilities

- **WHEN** the user selects either built-in theme
- **THEN** token colors remain visible against the code background at truecolor, 256 and 16 colors. Nonempty NO_COLOR and unsupported terminals preserve the same visible text with no decorative colors.

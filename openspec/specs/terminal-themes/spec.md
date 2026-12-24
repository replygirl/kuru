# terminal-themes Specification

## Purpose
Keep terminal presentation readable across supported color depths through finite
semantic palettes, while preserving textual meaning, layout and plain structured
output.

## Requirements

### Requirement: Semantic presentation palettes

The TUI SHALL resolve its current palette from invocation-local configuration.
The existing dark RGB default and light option MUST remain. Named palettes
including high-contrast dark and light SHALL cover all semantic roles with
bounded overrides, explicit reduced-color fallbacks and inherited syntax colors.
Style changes MUST preserve content, controls, operation identity, cursor
geometry, private history and permission decisions.

#### Scenario: Selected theme reaches current presentation

- **WHEN** a valid theme or role override is selected through existing configuration
- **THEN** transcript, tool cards, composer, dialogs, status and scene use that palette while preserving their textual content and geometry.

#### Scenario: Readable roles with limited colors

- **WHEN** a shipped theme is displayed in truecolor, 256 or classic 16 colors
- **THEN** text, accent, warnings, errors, information and code remain distinguishable against their backgrounds. Reduced motion and nonempty NO_COLOR remain effective.

### Requirement: Color capability negotiation

Nonempty `NO_COLOR` SHALL disable decorative color regardless of theme.

#### Scenario: Choose terminal colors
- **WHEN** the renderer determines the color capabilities and effective user settings
- **THEN** Otherwise
  Kuru SHALL select truecolor from a compatible advertised terminal with truecolor
  capability, 256-color from a 256-color terminal, or classic 16-color from a known
  classic terminal; unknown, dumb and monochrome terminals SHALL receive plain
  styling. Native Windows TUI startup MAY use its already-enabled VT output
  capability.
- **AND** A 16-color path MUST emit classic SGR color codes instead of RGB or
  indexed extended-color codes. Negotiation MUST NOT query a provider or mutate
  process-global environment.

#### Scenario: Color disabled
- **WHEN** nonempty NO_COLOR is inherited alongside a truecolor terminal and selected theme
- **THEN** completed TUI frames retain labels, symbols and keyboard actions without decorative foreground or background colors.

#### Scenario: Limited terminal
- **WHEN** the actual output terminal advertises 256-color or classic 16-color support
- **THEN** emitted color sequences stay within that depth, including the current scene and permission/error/status surfaces.

### Requirement: Textual meaning and plain data output

Permission choices, selected items, activity, warnings and errors SHALL remain
understandable through text and symbols independently of color. Human CLI color
SHALL follow the same theme and NO_COLOR policy only on a capable terminal stream;
Windows CLI output MUST confirm VT processing for the exact stream before
emitting color. Redirected output and structured JSON or JSONL MUST remain plain
and retain their existing bytes and redaction boundaries.

#### Scenario: Practical narrow and wide frames
- **WHEN** permission, error, status and Unicode-width content are rendered at 80 and 120 columns with plain or limited-color styling
- **THEN** their meaning, visible choices and cursor/layout behavior remain available without color alone.

#### Scenario: Structured or redirected output
- **WHEN** a command emits structured data or a human stream is redirected
- **THEN** output contains no decorative color escapes regardless of configured theme or terminal environment.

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

### Requirement: Nonblocking automatic palette

The interactive auto choice SHALL use dark until a checked light background
report allows it to repaint. A missing report MUST NOT delay startup or
ordinary controls. A terminal reply MUST NOT become draft text, command
input or a review decision. Noninteractive output and color-disabled
terminals MUST NOT send a background query.

#### Scenario: Late light or dark answer

- **WHEN** the first frame is complete and the terminal then reports its background
- **THEN** the automatic palette follows the answer without changing input or overriding a later manual selection.

#### Scenario: No report

- **WHEN** the terminal never responds
- **THEN** input, focus and paste still work and the dark palette stays visible.

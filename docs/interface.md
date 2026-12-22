# Terminal design

Kuru gives a changing peer pool a stable visual home: a spacious wordmark, an
open conversation canvas and a composer that holds model, effort and framework
values beside their shortcuts. Project and session context sit in the header.
The status line carries active work, elapsed time, cancellations, failures and
brief saved-setting confirmations. It stays quiet on an untouched welcome screen.
Request context is labelled as an estimate for the facing or active request,
with the local sizing method, window provenance and actual omission counts. The composer keeps its own
standing meter row beside the model, effort, framework and permission controls:
the last prepared request's context estimate with its window provenance, and a
labelled session cost estimate. An unknown price reads as `cost unknown`, never
as a zero charge or a quota. Very narrow terminals abbreviate that row — token
counts collapse to thousands and an assumed window keeps a `~` marker — before
any control is dropped. `/cost` separates known usage from incomplete reports
and API-equivalent estimates, and names the priced terms an incomplete estimate
could not apply. These measurements do not replace the model, effort, mode or
permission controls.

Ink surfaces, mint, blue, lilac, amber and rose distinguish identities and activity.
Color always accompanies readable labels. The ornamental alphabet is ordinary
ASCII; node and control symbols use standard terminal glyphs without an icon font.

## Framework portraits

| Framework | Geometry | Meaningful content |
| --- | --- | --- |
| IFS | Broken concentric orbits | Actual parts in role clusters |
| Polyvagal | Three layered flowing traces | Connection, mobilization, conservation |
| Freudian | Open triangle and interference traces | Desire, reality, standards |
| Jungian | Overlapping rosette contours | Patterns, shadow and shared memory |

Names and contour characters stay fixed. A faint color highlight moves through
the existing lines over 24 seconds, independently of typing; composition does not
trigger decoration or restart the ambient clock. The composer separator is static.
Ornament does not represent sentience, inferred work or invented communication.
Thinking, tools, speaking identities, relationship membership and message endpoints
come from runtime events while work is in progress. A completed response instead
uses its returned turn result: its text appears once with the returned speaker or
relationship and a subdued input/output token line. That line names tool-call and
peer-round limits independently. An empty model response appears as a separate
response outcome rather than a budget, and an older limited result whose cause was
not stored is labeled as an unspecified legacy limit.

`● you` identifies a message you sent. Replies from peers and relationships
start with `◆` even with colors disabled. A historic peer named `user` still
appears as `◆ user`. A part's name cannot turn its reply into a runtime notice.

Saved and reloaded replies, including older pages, restored sessions and search
results, carry the same speaker name as the live reply: a part's name, or a
relationship's kind and member names. They follow later part renames and
framework switches. The exception is a speaker the roster no longer lists: a
part, or a relationship that has been removed, shows the first 16 characters of
its identity, and a live reply changes to that when its relationship is removed.
Private peer messages and state notes stay out of the activity feed. Numbered
nodes map to the adjacent roster in compact sidebars.

The welcome scene uses the full canvas. During conversation, wide panes show a
smaller scene and the live roster alongside messages; narrow panes preserve chat,
status and composition. The editor expands for wrapped or multiline drafts, then
scrolls while preserving the caret. Model, effort and framework controls wrap into
two or three rows as needed. Very small terminals retain the editable draft.

On Windows, the terminal backend does not deliver atomic paste events. Pasted
or Alt-code combining text may lose accents; native committed-key acceptance
is separate from paste acceptance.

Pickers filter by typing or paste, mark the current value and scroll the selection
into view. The framework picker previews geometry before committing a change;
previews of other modes show their built-in members and are labeled as previews.
No-match results remain editable. Settings cannot change halfway through active
work; the status line explains that constraint without losing the draft.

Permission requests appear above the composer, with a redacted operation preview
and the exact file or whole-tool grant scope. Alt+1–4 select once, session,
always or deny without consuming ordinary draft input. Remembered choices are
unavailable when redaction or shortening prevents a complete scope display.
F5 or `/permissions` opens grant inspection; revocation acts on the selected
scope itself. Up/Down selects a grant and PgUp/PgDn scrolls its complete scope;
Delete revokes it. Pending replies belong to one foreground operation and are
discarded on cancellation, completion or shutdown.

## Reading Markdown

Your messages, replies and the provisional draft preserve source line breaks,
list numbers and backslash escapes. Headings, quotes, rules, nested bullets,
numbered lists and task boxes give the text structure. Use paired asterisks or
underscores for emphasis and bold, double tildes for strikethrough and backticks
for inline code. Indented and fenced code stays literal. The draft shows code
as soon as the opening fence line arrives. Partial markers and text cut off
from an opening block can remain plain until the next clear boundary.

Pipe tables use a header and a divider row with at least three dashes per
column. Long cells wrap. When columns would become too narrow, each record
appears as a list of fields labelled by the headers. If the header line exceeds
256 bytes, a numbered legend shows the full headings once and each stacked
record uses the same column numbers. Search still matches
the original source, including markup and link destinations.

Kuru uses [OSC 8 links](https://iterm2.com/feature-reporting/Hyperlinks_in_Terminal_Emulators.html)
for simple HTTP and HTTPS destinations on recognized, directly attached
terminals such as iTerm2, WezTerm, kitty, Ghostty, Windows Terminal and the
VS Code terminal. Use your terminal's link-opening gesture with mouse capture
enabled. Unknown terminals and multiplexers show the destination beside the
label unless the two match. Links with embedded credentials, misleading
address labels or unsupported schemes stay inert.

Help, settings, status messages, errors, notices and tool data remain literal.
HTML, mathematical notation, diagrams, images and footnotes keep their source
text. Session exports and headless output retain the original messages.

### Selection and terminal clipboard

Click targets come from the completed frame. A bar marks the selected public
message even with color and motion disabled. Header clicks toggle tool cards.
Composer clicks reuse the grapheme and wrapping rules used for keyboard
movement. A compact paste treats each edge as a caret position.

The clipboard writer accepts one bounded source text on an explicit request.
It reports only the handoff to the terminal. Native selection remains available
through mouse release. See [Select and copy](../apps/kuru-docs/reference/commands.md#select-and-copy)
for shortcuts, limits and fallbacks.

### Reading fenced code

Put the language on the opening fence to distinguish keywords, strings,
comments and other tokens. This example selects Rust.

````markdown
```rust
let answer = "hello"; // a greeting
```
````

Kuru recognizes Rust (`rs`), Python (`py`), JavaScript (`js`), TypeScript
(`ts`), JSX, TSX, Go, Java, Kotlin, Swift, C, C++ (`cpp`), C# (`csharp`),
Ruby, PHP, SQL, shell (`sh`, `bash`), PowerShell (`pwsh`, `ps1`), JSON, YAML
(`yml`), TOML, HTML, XML, CSS, Markdown (`md`), Dockerfile, Makefile and diff.
Labels are case-insensitive. The built-in scanner recognizes common syntax
and can approximate unusual dialects. It never runs the code.

An open draft uses its retained language label as soon as the opening line
is complete. Missing or unknown labels, an opening outside the retained draft,
unclosed settled blocks and blocks over 64 KiB or with a line over 4 KiB stay
readable without token colors. Inline and indented code keep their usual style.

The [palette](configuration.md#terminal-presentation) accepts `comment`,
`keyword`, `string`, `number`, `type`, `function`, `variable`, `operator` and
`punctuation`. Nonempty `NO_COLOR` or a terminal without color support
disables token colors. Wrapping, search and text stay the same.

## Motion and rendering

Motion stays on by default: ambient frames are capped at 4 FPS and factual work
indicators at 12.5 FPS. Editing does not accelerate animation. Terminal focus reporting
pauses decoration in background panes. `KURU_REDUCED_MOTION=1` provides a static
startup accessibility override; useful work status and elapsed seconds still
update. Animation never changes the draft or caret.

`apps/kuru-tui/src/ui.rs` maps events and input to view state and a supplied animation
clock. `ui/render.rs` draws layout, text and controls. `ui/scene.rs` draws the four
portraits from that state. Rendering never accesses providers or private memory.
The terminal uses pulldown-cmark offsets for inline styles. One layout path
counts, searches and draws rows. The viewport caches item heights and a single
restart point, including the current table header or fence when needed.

Public paging validates the selected session's complete predecessor metadata
chain once for an unchanged committed cut. A small view-local proof remembers
only exact totals and continuation coordinates from two pages, so following
older pages or searching sequentially reads bounded page metadata and bodies.
Every request still checks the actual selected revision; stale or unknown
continuations retain the full validation path. The initial proof remains linear
in turn count. Returning toward newer evicted pages can still repeat prefix
pages; this is not a constant-time random-access transcript.

## References and review

OMP's [semantic theme colors](https://github.com/can1357/oh-my-pi/blob/main/packages/coding-agent/src/modes/theme/schema.ts),
[animated loader](https://github.com/can1357/oh-my-pi/blob/main/packages/tui/src/components/loader.ts)
and [status line](https://github.com/can1357/oh-my-pi/blob/main/packages/coding-agent/src/tui/status-line.ts)
informed the use of semantic accents and small purposeful motion.
[OpenCode](https://github.com/anomalyco/opencode) and
[Crush](https://github.com/charmbracelet/crush) informed the study of open terminal
layouts and a stronger wordmark. Kuru's portraits and palette are original code.

Export actual rendered terminal cells with:

```sh
KURU_VISUAL_ARTIFACTS=/tmp/kuru-visual mise exec -- cargo test -p kuru --test visual --locked
mise exec -- cargo test -p kuru --test visual --locked frame_cost_profile -- --ignored --nocapture
```

The first command writes HTML and text review artifacts. The second explicitly
runs the machine-dependent frame-cost profile, excluded from timing assertions
in normal tests. See [the verification record](verification.md) for measurements.

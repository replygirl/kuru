# Design

## Context

The TUI already receives FocusLost and FocusGained events, associates
completions with operation generations and owns mode cleanup through a guard.
The existing session title contains a sanitized session suffix. A single
signal flag is drained by the next frame.

## Goals / Non-Goals

Keep focus and notification decisions local to the terminal. Preserve the
single input stream, title wording and ordinary headless output. Neither
host discovery nor delivery should need a helper process, timer or OS service.

## Decisions

- Use the existing pending signal for new completion and review events.
  Rendering a visible status cannot identify a new result, and can repeat
  during resize, spinner or token updates.
- Choose the route once for each interactive terminal. Use a fixed OSC 9
  request terminated by ST and one separate BEL. This avoids a second
  audible bell or a dynamic payload. The route list follows
  [iTerm2](https://iterm2.com/documentation-escape-codes.html),
  [kitty](https://sw.kovidgoyal.net/kitty/desktop-notifications/),
  [WezTerm](https://wezterm.org/escape-sequences.html) and
  [Ghostty](https://ghostty.org/docs/vt/osc/9). An ambiguous terminal name
  cannot establish support. Only wrap for a recognized direct tmux path
  using [DCS passthrough](https://github.com/tmux/tmux/wiki/FAQ).
- Pair the [xterm stack](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html)
  on supported Unix terminals, including
  [kitty](https://github.com/kovidgoyal/kitty/blob/master/kitty/window.py#L2413-L2422),
  [Ghostty](https://github.com/ghostty-org/ghostty/blob/main/src/terminal/stream.zig#L2541-L2554)
  and [Alacritty](https://github.com/alacritty/alacritty/blob/master/alacritty_terminal/src/term/mod.rs#L2066-L2084).
  Keep the exact previous Windows title as private UTF-16 in the platform
  boundary using [GetConsoleTitleW](https://learn.microsoft.com/en-us/windows/console/getconsoletitle)
  and [SetConsoleTitleW](https://learn.microsoft.com/en-us/windows/console/setconsoletitle).
  Querying title text through the terminal would compete with user input
  and introduce untrusted reply parsing.

## Risks / Trade-offs

- [Incomplete terminal hints] → Send only the bell on unknown routes.
  Document that focus, forwarding and desktop policy remain host decisions.
- [Failed capture or cleanup] → Skip unsupported titles. Preserve explicit
  restoration and retry through the guard on error. Test the real terminal
  and hidden console independently from pure byte checks.

## Operational surface

Only the existing installed interactive binary enables these effects,
after confirming both standard handles are terminals. No new listener,
secret, helper, syscall outside the audited console module or build input
is required. Terminal and desktop preferences control popup delivery.

## Integration contract

The schema and configuration parser share three string choices. The
interactive loop consumes one pending bit per frame independent of title
ownership. Loopback fixtures hold a speaking response until the PTY or
ConPTY has confirmed the focus transition through a completed draft frame.
The Windows observer shares the private child console and checks the
actual saved and restored title independently.

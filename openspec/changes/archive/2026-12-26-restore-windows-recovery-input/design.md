# Design

## Context

On Windows, crossterm clears processed, line and echo input to enter raw mode. Its exit helper sets all three flags unconditionally. A console with echo initially off therefore comes back with echo enabled. The observer's 435 to 439 transition matches this exactly.

## Decisions

Use the retained platform console guard for the prompt's actual standard input and standard error before displaying anything. Restore the saved modes directly after reading and let the guard retry on early returns. Calling the Windows raw-mode exit helper first would turn echo on even for callers that had it disabled. Keep crossterm's saved-terminal restoration on Unix.

## Operational surface

The existing native Windows x64 and Arm64 jobs run the real CLI under ConPTY. Unix checks use an isolated PTY. Synthetic replies require no credential, network service or listener.

## Risks / Trade-offs

Using the chat guard's default standard output would reject valid commands with redirected output. Exercise that case and keep the independent observer's exact comparison and hidden-input checks.

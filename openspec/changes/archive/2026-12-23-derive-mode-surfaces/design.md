# Design

## Context

The command parser and wire probe use `Mode::ALL`. The view also accepts a string, including a captured file identity. The existing fallback paints the first built-in in two separate matches. Public descriptions and artwork are authored in place.

## Goals / Non-Goals

Keep the registration checks in the packages that own each surface. The runtime has no use for terminal geometry or site typography. The shipped definitions stay byte-for-byte unchanged.

## Decisions

- Pair a terminal label and its drawing function in one selection. Require an explicit match for a shipped identity. A second independent string switch can accidentally make a new label preview someone else's portrait.
- Derive lists where the needed data is present. Exercise the hand-authored commands, portraits, anchors and schema in tests. Generating all documentation would add a source build dependency for the docs app and lose control of the prose.
- Exercise each registration in the existing CLI lifecycle and through a synthetic visual fixture. An isolated user directory and an invocation override expose a silent default to IFS without touching an actual user's profiles.

## Risks / Trade-offs

- [A content check may depend on markup] → Anchor it on mode links, IDs and names, independent of sentence order and line wrapping.
- [A stale or malformed mode string reaches the view] → Render a neutral symbol and only known member data. Keep activation checks in the existing parser and catalog.
- [A change to the singular count leaves a stale PTY wait] → Check zero, one and multiple turns and update the existing completed-frame assertions.

## Operational surface

Select a current mode, preview another at narrow and wide sizes, run and resume an ordinary command and compare stored identities. Confirm the fallback with a malformed label passed directly to the renderer. No state migration or new operational switch is needed.

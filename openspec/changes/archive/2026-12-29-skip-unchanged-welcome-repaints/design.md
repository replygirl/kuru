# Design

## Context

A terminal read may include both the first frame's background question and a following paint. The existing Unix theme test assumes the question is the last byte sequence received. An empty result from the new asynchronous welcome read also marks the screen dirty despite leaving its contents unchanged.

## Decisions

Keep the first paint independent of memory. Repaint after a visible result changes or when a replacement welcome still needs its own lookup. For the PTY assertion, isolate the bytes before the first question and check the completed composer, text and background there. Continue to require exactly one query and verify the selected color and submitted draft.

## Risks / Trade-offs

A previous session's completion can unblock a current lookup even if its rows are stale. Test both this transition and the normal empty and populated cases. Decode just the bounded startup prefix in the test fixture.

## Operational surface

The native terminal remains interactive during startup. The change introduces no new input, setting, service or permission.

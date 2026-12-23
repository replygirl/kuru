# Design

## Context

A single ordering put the title between a running session and its workspace. UUIDs, pending or fork state, checkout and title can together exceed the 80-column picker. Changing the order for every row also cuts off the title of a saved pending fork.

## Decisions

Place the checkout immediately after the status for live sessions and keep a location warning attached to the checkout it describes. For a saved session with a usable directory, keep the title first so users can recognize their named forks. Filtering and actions continue to use the complete row.

## Risks / Trade-offs

A long checkout can truncate a live title. Exercise a long title and full ID in the actual picker, and keep the 80-column named pending fork test.

## Operational surface

Local terminal output only. No service, new connection, credential, binary or runtime setting.

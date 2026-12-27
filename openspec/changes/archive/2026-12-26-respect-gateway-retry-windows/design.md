# Design

## Context

The gateway reduced both send and connection retry advice to a single optional delay. Its two-minute limit protects the reply loop. Applying it to a poll or login erased valid server guidance and made the receiver reconnect after its ordinary short local delay. Discord's separate session-start timer had the same cutoff in milliseconds.

## Decisions

Keep the server minimum when reading a rate-limit response and convert Discord's reset interval in milliseconds. Apply the existing two-minute reply limit when turning a delay into a send outcome. Receivers already choose the longer of their local backoff and the service delay. Keep a stopped receiver immediately interruptible even when no future timer can represent the interval.

## Risks / Trade-offs

A long throttle can leave one service waiting. Status already reports the throttle and cancellation stays available. Keep the existing behavior for missing guidance and never infer permission to repeat an uncertain send.

## Integration contract

Use the existing loopback HTTP and Discord fixtures with synthetic credentials. The gateway crate interprets HTTP seconds and Discord millisecond fields. The application owns waiting and stopping. Keep the existing public connection and send outcome types.

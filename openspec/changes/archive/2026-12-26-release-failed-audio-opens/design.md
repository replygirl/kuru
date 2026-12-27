# Design

## Context

maudio 0.1.16 registers a boxed callback before device initialization. In the failure path no device owner exists to release that box. Capture used a strong reference to preallocated storage and playback moved the entire recording into the closure.

## Decisions

Keep the cursor and PCM in one stream-owned allocation. A callback upgrades a weak reference for one invocation, with nonblocking capture writes and immutable playback. Stop and release the device before extracting a successful recording. This preserves the buffer bound without a second audio copy, an extra audio lock or native interop.

## Integration contract

The public start, progress, cancellation and finish calls are unchanged. Exercise the real maudio builder against its null backend with an invalid channel count for failure and valid mono streams for completion. Explicit backend denial still maps to a fixed diagnostic. Silent input alone cannot tell a quiet room from inaccessible audio.

## Risks / Trade-offs

A failed native initialization can still strand the dependency's small callback box and a weak allocation header until process exit. Its contents must have no continuing access to PCM. Only a change to the dependency can address the box itself. No user device or permission setting is touched during verification.

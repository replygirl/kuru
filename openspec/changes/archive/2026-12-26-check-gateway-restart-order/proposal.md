## Why

In the native Linux restart case the fixture reported a wrong recipient at
index 13. The scenario crosses approval, recovery and a second receiver
lifetime, so an index alone does not identify which response was sent.

## What Changes

In `apps/kuru-tui/tests/support/gateway_session.rs`, identify the observed
delivery without printing a payload. Separate the edited replay and
subsequent terminal admission checks at observable protocol boundaries.
Exercise the documented interaction with the active driver and preserve
the recipient, provider, private-content and once-only assertions.

## Impact

This uses the existing synthetic Telegram and PTY test. No live provider
or new CI job is required.

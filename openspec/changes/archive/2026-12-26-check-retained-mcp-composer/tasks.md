# Tasks

## 1. Test the existing behavior

- [x] 1.1 Check the retained draft in `mcp_inputs.rs` using the existing composer wait. Exercise dismissal and retry through the PTY and leave native cursor confirmation to Windows CI.

## Observed checks

The failed Windows run showed the cancellation notice, two turns and the full draft at the same time. The existing empty-composer helper required placeholder text on that screen. The integrated macOS PTY passed request, dismissal and retry against the local server. Windows CI exercises the corrected ConPTY cursor check.

# Tasks

## 1. Detached turns

- [x] 1.1 Synchronize the gated provider in `ui/runtime_tests.rs` with client removal in `ui/control.rs`, with a bounded diagnostic when detach stalls.
- [x] 1.2 Exercise EOF, read failure, draw failure and Escape in the real terminal loop, assert provider cleanup and verify the presence or absence of the reply after reopening.
- [x] 1.3 Recheck the native detach and cancellation PTYs and host and Windows-target terminal checks.

## Evidence

- On macOS, the real loop reopened four independent managed Dolt stores and found the completed reply exactly once after EOF, read failure and draw failure, and zero times after Escape. Each case dropped every active provider future. The initial draw and completion-race neighbors passed too.
- The real control relay reconnect, terminal detach PTY and provider-cancellation PTY passed. The latter exercised another turn with the preserved draft.
- Rust formatting, locked terminal typecheck and Clippy for the host and Windows target passed. Native Windows and Linux execution and combined coverage remain CI work. No interactive accounts or live providers ran.

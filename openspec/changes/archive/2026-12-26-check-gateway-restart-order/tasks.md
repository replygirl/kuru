## 1. Receiver restart

- [x] 1.1 Check delivery order across receiver lifetimes in `apps/kuru-tui/tests/support/gateway_session.rs`, keeping diagnostics payload-free. Verify with the isolated native restart scenario and the adjacent driver case, checking actual recipients, counts and tool effects.

## Observed checks

The original #516 fixture passed once on macOS Arm64. Waiting only for the
edited update to be acknowledged reproduced Linux's failure at delivery
13. The new diagnostics identified a review for the appointed synthetic
account 90 while the resumed terminal was idle. The documented handoff
permits that review. The assertion expecting a refusal was premature.

With the local terminal paused at its own file permission request, the
restart and idle-attachment cases passed together. Three more isolated
restart runs passed. The receiver acknowledged each update, the busy
attempt made no additional provider contact, and the original file
contents survived cancellation. The restart case checked the resumed
conversation at both 120 by 35 and 80 by 24. Workspace Rust formatting
and the terminal target's all-feature Clippy passed. Linux verification
on the updated PR is pending.

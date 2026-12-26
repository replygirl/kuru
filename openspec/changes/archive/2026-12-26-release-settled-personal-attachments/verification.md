# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Lose the owner following a personal append, settle using its replacement and release the attachment -> The memory and runtime cases first failed with a closed store after a replacement owner proved the append. The same cases now settle the note once, release the retired attachment and complete the next turn. Existing live-owner recovery and unscoped-note routing passed.
- [x] 1.2 @regression (agent) Cancel an outstanding personal open -> With the real owner lock held the turn initially exceeded the cancellation bound. It now returns the typed cancellation, leaves no personal access active and succeeds on the next request. All three focused macOS cases and all-target Clippy for memory and runtime passed.
- [x] 1.3 @equivalence (agent) Compare the personal service change with its merged parent -> Compared both sides of 9d943dfc6. The handshake remained at 2.16, with no change to the protocol surface. The guide and the earlier change record now describe the existing scope field. docs:check passed.

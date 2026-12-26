# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Hold service and access during a duplicate wake -> With service and access held together the old order produced the same lock acquisition error as the restart case. The duplicate now returns idle. Access contention without a receiver still surfaces an error, an unmatched profile stays idle and the authorized cold request finds exactly its own plan.
- [x] 1.2 @integration (agent) Run cold and duplicate wake-ups with an unconfirmed delivery and restart the receiver -> Three state tests and three native terminal tests passed on macOS. Restart after the lost reply retained the original single charge and did not repeat provider work or send the message again. Formatting and all-target terminal Clippy passed.

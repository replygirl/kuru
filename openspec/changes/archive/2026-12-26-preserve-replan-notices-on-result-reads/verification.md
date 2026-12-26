# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Activate nested instructions ahead of a retained-result read in the same batch -> The managed dispatch regression first failed with invalid tool recovery page. It then passed after checking the skipped read's call ID, notice and fresh continuation. Neither stale file write ran.
- [x] 1.2 @unit (agent) Supply a malformed executed recovery page -> The invalid-page regression still refused malformed page data and preserved both capture count and retained bytes.
- [x] 1.3 @regression (agent) Build the combined runtime and exercise interrupted control and tool batch state -> Ten runtime cases passed, covering interrupted control, retired batches, active inbox, owned shutdown and exact stale-call settlement. The combined runtime and test Clippy passed on macOS.

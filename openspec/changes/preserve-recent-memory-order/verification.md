# Verification

## 1. Newest suffix [critical]

- [ ] 1.1 @regression (agent) Compare the live dream-history case and a four-row SQL fixture before and after the query change -> a limit of one selects the current report and a limit of two selects the last two matches
- [x] 1.2 @integration (agent) Exercise history, history windows and durable notes on both views -> the real Dolt history test passed for nine limit and view combinations across all three readers. Both physical plan tests passed, including bounded reverse index access for the legacy and current projections.

## 2. User-facing behavior

- [ ] 2.1 @e2e (agent) Run the real memory, runtime and terminal cases that read saved sessions or dream reports -> recent records remain available through the existing commands

## Reproduction

The same test query ran against the verified macOS Arm64 binaries from Dolt 2.3.5 and 2.9.1. The fixture inserted three rows for the selected namespace at sequences 1, 3 and 4 and another namespace at sequence 2. The nested SQL returned 4 for a limit of one and 3, 4 for two on 2.3.5. On 2.9.1 it returned 1 and 1, 3 respectively. The direct descending query returned 4, 3 on both. The runtime regression reproduced in isolation at the assertion comparing the last stored report with the new report.

A second isolated failure in
`child_requests_refresh_parent_rows_and_trim_the_farthest_before_local_context`
also selected the wrong note when limited to one. With the new
`ORDER BY namespace DESC, sequence DESC LIMIT 2`, both command-line
engines returned 4, 3. On both, `EXPLAIN PLAN` reported a reverse
indexed access on namespace and sequence under a limit of two.
The independent next-session-order aggregate still returned 100 for an
interleaved fixture whose highest updated order was 99.

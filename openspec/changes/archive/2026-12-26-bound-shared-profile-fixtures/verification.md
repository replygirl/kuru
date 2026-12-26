# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Compare the Windows failure and the unoptimized fixture stack before and after the split -> Windows job 160693791016 overflowed in shared_profile. On unoptimized macOS arm64 the largest observed driver frame fell from 331776 to 160192 bytes and the proposal phase from 244608 to 145120 after splitting the phases. No stack setting changed. Windows confirmation belongs to the updated native CI run.
- [x] 1.2 @integration (agent) Exercise the two real projects and the shared owner -> Five real managed runtime cases passed on macOS, covering project isolation, profile consent, corrections, cancellation, rerouting and close. The separate runtime closing-scope audit and format:code passed. Package lint runs in the push hook.

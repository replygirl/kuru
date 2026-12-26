# Verification

## 1. Native services remain isolated [critical]

- [x] 1.1 @integration (agent) Exercise the platform record interface with isolated backing records -> The shared synthetic registry held the same opaque account in two distinct services. MCP serialized to its original bytes, memory reopened its own record and both refused transplanted envelopes as corrupt.
- [x] 1.2 @regression (agent) Check native record creation, stale writes and typed errors -> Nine macOS platform contract cases passed, including rejected stale publication, failed writeback and diagnostic redaction. The test that accesses the host's native credential facility was excluded.

## 2. Checked key handoff and recovery [critical]

- [x] 2.1 @integration (agent) Race first use and interrupt handoff with real retained directories, native locks and a synthetic credential backend -> Two retained directory handles raced and one native item and one presentation won. Unattended setup touched no key or directory entry. A refused presentation left a pending marker and retried the same key.
- [x] 2.2 @integration (agent) Exercise unavailable, missing, denied, malformed, changed and wrong key paths -> The eight macOS key tests covered missing, unavailable, denied and wrong bytes, failed readback, a lost key during presentation, stale marker, unknown version, oversize, replacement, links and relaxed permissions. None replaced an enrolled key.
- [x] 2.3 @integration (agent) Resolve an existing identity in a fresh directory with recovery -> An isolated directory supplied only a serialized public backup identity. The matching recovery value reproduced the source key. Wrong, truncated and malformed values failed, with zero backend calls and no local enrollment.

## Scope

These are contract and owner lifecycle checks using synthetic Kuru credentials. The macOS memory run passed 16 cases, including personal-store guards and the real Dolt sealed-value proof. Native OS credentials, a terminal prompt and use of the new key by live stores remain outside this stage. Linux and Windows native execution and combined coverage are reserved for CI.

Both packages passed host and Windows-target Clippy and host typecheck. Workspace formatting, delivery repository checks and managed Cospec checks passed. The dependency lock contains only the three direct dependency entries required by these packages. This stage leaves published workflows and documentation unchanged.

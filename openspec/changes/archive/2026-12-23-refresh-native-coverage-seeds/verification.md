# Verification

## 1. Cache correctness and native completion [critical]

- [x] 1.1 @integration (agent) Exercise delivery checks against both shipped workflow files -> All 42 release workflow tests passed with the pinned fixture tools. Both keys include root and member manifests, the Rust toolchain, lockfiles and mise configuration. The OS and mode fallback and the receipt-first save guard remain in place.
- [x] 1.2 @regression (agent) Inspect real Windows partition times and run the deadline and receipt checks -> Five seed, deadline and supervision tests passed, as did tooling lint and documentation checks. On run 51454956802 all eight Windows jobs compiled 421 units. Setup plus the slowest build took 27m42s. Adding the longest successful test phase (9m49s) leaves more than seven minutes before a 45-minute test deadline and ten minutes for diagnostics.
- [~] 1.3 @runtime (agent) Observe a changed seed on a subsequent native main run -> defer: Only partition 1 on main exports this cache after a successful receipt. At archive time the workflows have only been exercised by the local contract tests.

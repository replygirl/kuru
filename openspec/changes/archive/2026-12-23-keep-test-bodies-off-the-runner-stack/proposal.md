# Proposal

## Why

Three tests that reopen real stores exceeded the default thread stack as their async bodies grew. The closing helper carried the whole test through each layer of teardown.

## What Changes

Pin each body once at the memory test support boundary. Compare the enclosing future size for small and large fixtures in `test_support/closing.rs` and exercise cleanup on every exit. In the runtime wording and relationship tests, restore the original scenarios wherever the common helper removes the need to split or pin them.

## Impact

One small allocation per test using the helper and one deterministic size check. Existing ownership, assertions, thread stack settings, production binaries and CI gates stay unchanged.

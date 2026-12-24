# Tasks

## 1. Rust callbacks

- [x] 1.1 Demonstrate a missed test in the runtime tree and a failing Git fixture covering current and dependent packages.
- [x] 1.2 Follow callback paths without treating unrelated variables as calls. Run the fixture again, compare real selections and check delivery lint, docs and formatting.

## Observations

The Git fixture initially selected only the direct caller. It now includes the callback in the same package and the qualified callback through a second package's helper, and leaves the similarly named local binding out. A second reproduction failed when an embedded script's closing brace ended the scanner's function scope. Replaying a change to `hook_annotation` on runtime sources now reaches `parallel_post_hooks_settle_independently_but_rejoin_in_original_call_order`. The delivery fixture passed on macOS under the default test stack with bounded capture boxed. Delivery lint, tooling, documentation links, formatting and strict validation passed locally. Hosted PR checks follow the push.

# Design

## Context

The same Cargo test binary launches directly and from an independently prepared private copy. Even after stripping the copy, generated code and runtime profiling data grow as the linked application grows. On Linux this exhausted the byte budget inherited from older updaters. Separately, job 158815538890 measured a 318,852,640 byte uninstrumented Linux input before stripping, beyond the 268,435,456 byte private copy limit. Apply the Linux test debug setting on the app worker after cache lookup, independently of instrumentation.

## Decisions

Use the existing Cargo test build path. Measure a small optimization on the largest workspace contributors before settling the scope. Keep debug assertions, checked arithmetic, profile collection and the entire native installer exercise. Preserve independent copy checks and report the size at the contract boundary so a regression is diagnosable. Validate the affected test profile in PRs that change that profile.

## Risks / Trade-offs

Optimization can lengthen test compilation, change code layout and affect coverage. Limit the scope using measured size and timing, then verify the existing gates. Increasing the limit would leave previously installed clients unable to update.

## Operational surface

Use the existing locked Rust toolchain and bundled full engine on native CI runners. Exercise the native package at the current runner architecture with isolated test state. No external service, new listener, secret or release is needed.

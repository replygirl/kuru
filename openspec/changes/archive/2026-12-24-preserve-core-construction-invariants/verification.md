# Verification

## 1. Construction and authority [critical]

- [x] 1.1 @regression (agent) Resolve sources, rejected inputs, model facts and defaults -> Exact existing source and fallback assertions pass unchanged.
- [x] 1.2 @equivalence (agent) Run the full existing core tests with no recording variables -> Existing version, prompt and declaration fixtures pass without updates.
- [x] 1.3 @eval (agent) Exercise built-in interpretations and an authored composition -> Stable policy identities and effective choices survive.

## 2. Checks

- [x] 2.1 @integration (agent) Check the package with explicit panic lints and run its standard checks -> No unreasoned exception, compile failure or lint failure.

## Source review

- `config.rs`, `config/references.rs` and `prompt_sources.rs` derive path, reference, indentation and fence cuts from delimiter positions or counted ASCII bytes. Frontmatter is independently UTF-8 checked and capped at 8 KiB within each file cap. Value clipping uses full code points and the ellipsis requires at least three bytes. Diagnostic spans now round down to the nearest character boundary, including out-of-range spans. The command-line overrides and authority claim builders fail before publishing incomplete state.
- `framework.rs` copies only a checked identifier into its fixed field. `types.rs` backs up from the JSON budget to a character boundary. `policy/layout.rs` only constructs a scope after checking the final 64 bytes as ASCII hex. Opening and activation searches use complete word matches. Glob and permission matcher vectors include the initial state and loop over the exact token count. Prefix checks in shell, conversation and policy version validation take the current enumeration index.
- `policy/composition.rs` materializes every member and all advertised axis choices before selecting a governor. Per-identity visibility is checked against contributed policies. Required roles must match incoming parts before qualification, whose maps are filled in the same loop. Participation limits are nonzero and strictly below the candidate count when selecting a replacement. Development effects and membership edits use positions from the same unresized collection.
- Policy digest inputs contain typed JSON-compatible values. Sorted JSON bytes and the existing golden files remain the authority for identity. Every shipped seed table, default and resolved profile is checked as one of `Mode::ALL`. Configured and restored choices use the fallible mode catalog. A separate outside-delivery correction covers a missed saved-mode caller.

## Static evidence

On the isolated core change, `mise exec -- cargo clippy --no-deps -p kuru-core --lib --all-features --locked -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic -D clippy::unreachable -D clippy::todo -D clippy::unimplemented` passed. The corresponding runtime panic-policy check belongs to the later runtime invariant change.

- On Apple silicon macOS, `mise exec -- cargo test -p kuru-core --all-targets --all-features --locked -- --test-threads=1` passed all 281 cases in 29 test executables on the integrated branch. These include untrusted configuration and attribution failures, unknown model sources, effective reserve selection, UTF-8 diagnostics, all registered identities, authored discovery and composition tests. The run used no recording overrides and made no golden, version or schema changes.
- `mise exec -- cargo check -p kuru-core -p kuru-runtime --all-targets --all-features --locked`, the local package formatter and `mise exec -- target/debug/kuru-delivery repo --root .` passed. Cross-target package lints belong to the integrated panic policy checks. Native Linux and Windows execution remains with CI.

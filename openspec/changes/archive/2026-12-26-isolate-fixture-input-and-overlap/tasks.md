# Tasks

## 1. Isolate subprocess input

- [x] 1.1 Give the CLI cancellation fixture empty input in apps/kuru-tui/tests/cli.rs and compare completion before and after the change under a held-open pipe, including the authored-mode control.
- [x] 1.2 Give the selector empty input in packages/kuru-delivery/tests/repo_validation.rs and verify fallback, filtering and failure propagation with the caller's pipe still open.

## 2. Observe gated reads

- [x] 2.1 Replace the fixed waits in packages/kuru-runtime/src/tests.rs and release the web response stream after the complete write. Run both overlap fixtures and check the second call settles before releasing the first, with results in provider order.

## Local evidence

On macOS, a terminal-fed `cat | cargo test` kept the caller's pipe open. Before the changes, the CLI cancellation case and the delivery selector stayed pending until EOF and finished in 35.91 s and 45.81 s respectively. After the changes, both successful summaries appeared while the same pipe setup was still open. Times are observations and do not decide the outcome.

- `kuru --test cli` passed the cancellation and authored-mode exit-dream tests in 15.64 s combined. The authored-mode fixture already supplied empty input.
- `kuru-delivery --features tooling --test repo_validation` passed the changed-test selector case in 20.30 s. Its stub still reads from the selector and fails if it receives another filter.
- `kuru-runtime --lib` passed the two gated overlap cases, the single-slot control and the asynchronous cleanup check. The released search settled first. The provider saw both receipts in request order and the complete loopback body arrived.

Rustfmt and host Clippy with warnings denied passed on the affected test targets. The new input setup is Unix-only. Windows cross-lint, other native platforms and full coverage remain for CI. No production code or documentation changed.

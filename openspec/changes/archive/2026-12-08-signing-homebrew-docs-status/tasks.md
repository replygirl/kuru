# Tasks

## 1. Correct stale statements

- [x] 1.1 Rewrite the deferred-signing sentence in `docs/verification.md` to match the Release workflow's "Verify exact staged publisher signature" and "Accept native Homebrew install and previous-release upgrade" steps, linking `release.md#native-signing-setup` and `release.md#homebrew-tap-setup-and-recovery`, and verify the headings exist and the docs link check passes.
- [x] 1.2 Remove the deferred-Homebrew sentence from `docs/install.md` and link its own "Install with Homebrew" section, and verify the anchor resolves in the docs link check.
- [x] 1.3 Make the same correction in `apps/kuru-docs/guide/installation.md`, and verify the anchor resolves in the docs link check.

## 2. Verification

- [x] 2.1 Run `mise run docs:check`, `mise run cospec:validate`, `mise run cospec:managed:check` and strict change validation, and record observed results below.

Archive this record through Cospec before the final branch commit.

## Observed evidence

On 2026-12-08, from main `6997e744`: the headings `Native signing setup` and
`Homebrew tap setup and recovery` exist in `docs/release.md`, and the new text was
written against the Release workflow's "Verify exact staged publisher signature"
(non-Linux legs: macOS arm64 and both Windows targets) and "Accept native Homebrew
install and previous-release upgrade" (Unix legs) steps. It claims no macOS or
Linux public-download job and no stapled notarization tickets. The v0.12.0
[Release run](https://github.com/replygirl/kuru/actions/runs/47936990117) is cited
as observed evidence, not re-inspected here.

`mise run docs:check` exited 0 (formatting, lint, VitePress build, and public
artifact/local link/anchor checks). `mise run cospec:validate` reported 0 errors
and 0 warnings. `mise run cospec:managed:check` reported no drift. Strict change
validation reported 0 errors and 0 warnings, and the apply gate exited 0.

Not run: cargo tests and coverage, because no Rust, workflow, test or dependency
file changes. Hosted CI on the PR remains the merge requirement.

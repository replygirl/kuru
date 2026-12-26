# Verification

## 1. Runtime and tooling equivalence

- [x] 1.1 @equivalence (agent) Run the existing archive format, update, staged ownership and delivery tooling fixtures -> Valid output stays byte-compatible, invalid inputs fail, ownership and cleanup stay proved.
- [x] 1.2 @integration (agent) Run host and Windows-target lint, repository guards and strict Cospec checks -> No unreviewed delivery assertions or policy changes.
- [~] 1.3 @e2e (agent) Check CI for ordinary native installation and previous release acceptance on supported platforms -> defer: Native cross-platform installation and previous-release updates run in the hosted acceptance jobs. No release or external update was attempted in this local review.

## Source audit

- ZIP records validate offsets and lengths before bounded decompression. The compressed view must still lie in the original byte buffer. The stream advances by the decoder's measured input and output counts. The writer accepts only the audited member modes. A packaging source may have another link, but publication and update state still require the retained private destination.
- A release version has exactly three numeric components. Manifest editing finds matching ASCII quotes before slicing. Complete target and checksum inventories precede the Homebrew substitutions. Shell support uses positions in the same fixed materialized inventory. The embedded dependency source checks use a complete fixed ASCII commit and a final ASCII checksum delimiter.
- The coverage input parser requires each step's exact environment keys. Optional paths check presence before lookup. Recorded invocation slices use checked addition against the assignment. Line segments retain indices created from the same bounded region vector. LCOV files and partition attempts must be present before merging. The repository scanner uses character positions and skips comments and literals.
- An absent Unix output pipe is disabled in the select loop while cleanup watches the owner and remaining pipes. Windows helper failures need the exact helper exit result before disposing of private handoff material. Receipt and recovery behavior remain subject to native installation acceptance.

## 2. Tooling fixture boundary

- [x] 2.1 @regression (agent) Start the delivery fixture binary with malformed coverage timing in the child environment -> The child reports an invalid job window before Git dispatch and exits with an ordinary error without panicking.
- [x] 2.2 @integration (agent) Exercise existing trace, isolated Git and fixture deadline cases -> Valid calls still use the established job window, assert childless operation and report trace diagnostics on failure.

- The coverage line-order debug check follows ordered insertion into the final file table. The paced HTTP request assertion runs only in the test server. Delivery's scanner fixture is a tooling-feature binary even though its source lives under `tests/`. Its new fallible helpers cover deadline lookup, temporary directory and configuration creation, and Git trace and child checks without changing the feature set of builds or the job's evidence reserve.

## Host observations

The full `mise run //packages/kuru-archive:test` completed 9 cases on macOS Arm64, including malformed and duplicate records, size caps and byte substitution. Both production-only Clippy invocations passed with `--locked --no-deps`, warnings as errors and the six panic restrictions. The archive library and the delivery library and binaries (with `--features tooling`) remained in scope, including the fixture executable used to observe child processes.
Focused `cargo test --locked -p kuru-delivery --all-features` ran 203 library cases (78.94s) and 13 advisory fixtures (12.83s). The fixtures include real Git trace checks, isolated configuration, malformed job timing rejected before Git dispatch, and bounded output cleanup across failure, inherited pipes and live descendants. The separate source contract caught stale counts at the newly tested launch site. Its updated assertions cover the fallible derivation, with the expected callers still enumerated.

The Windows parent now pairs each failed handoff with the same `STARTUP + CLEANUP` observation it requires. After the source fixture flagged the old `Option` spelling, its single check was changed to match that pair. The launch-derivation and five repository checks all passed. The `lint` and `typecheck` tasks of both packages, delivery's `lint:windows` and `lint:shell`, and `lint:tooling` passed in the combined graph (284.46s). No native Windows behavior is claimed from this target lint.

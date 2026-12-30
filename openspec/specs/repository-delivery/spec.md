# repository-delivery Specification

## Purpose
Keep the Rust monorepo reproducible through pinned tools and dependencies,
cospec change artifacts, meaningful coverage and automated quality gates.
Provide documented source installation and verified, atomic release updates.

## Requirements

### Requirement: Reproducible workspace quality gates

The repository SHALL use apps/ and packages/, pinned Rust/mise tooling, hk hooks,
cospec change gates, Cargo.lock, and CI checks for format, lint, tests and at
least 95% workspace line coverage from meaningful behavioral tests.

#### Scenario: Check a workspace revision
- **WHEN** a contributor or CI runner invokes the repository quality gates
- **THEN** Native
  Windows x64/MSVC verification SHALL be required by the aggregate CI gate. Windows-only behavior MUST be executed and measured on Windows, not inferred
  from Unix checks or compiled-out tests. The existing standalone archive and native platform coverage checks SHALL
  also enforce at least 95% by their cargo-llvm-cov line metric.
- **AND** Test additions
  SHALL exercise observable contracts and failure modes; application exclusions,
  metric substitutions and threshold reductions MUST NOT satisfy the minimum.

#### Scenario: Coverage regression
- **WHEN** measured workspace line coverage is below 95 percent
- **THEN** the coverage check fails rather than silently reducing the threshold or excluding application code.

#### Scenario: Native Windows gate fails
- **WHEN** the Windows job has a failing required test or coverage check
- **THEN** the aggregate gate fails regardless of successful macOS and Linux jobs.

#### Scenario: Package coverage is below the minimum
- **WHEN** a standalone archive or native platform coverage check measures less than 95 percent
- **THEN** that package check fails while its complete application source inventory and existing line metric remain included.

### Requirement: Source and mise installation

The repository SHALL document mise GitHub binary installation and compiler-free
platform shell installation before source installation. Windows instructions
SHALL use native PowerShell and its matching executable archive. Source
installation SHALL use the pinned Rust toolchain through prepared app mise
tasks, include the target's embedded runtime and support an explicit destination.
Mise instructions SHALL distinguish installation from activation and explain
exact version selection.

#### Scenario: Direct mise installation
- **WHEN** a user selects a published Kuru version through mise's GitHub backend
- **THEN** mise installs the matching native executable without a checkout or compiler and can activate it for invocation.

#### Scenario: Candidate mise installation before publication
- **WHEN** native acceptance routes the real mise GitHub backend through supported URL replacements to simulated release metadata and the exact staged Windows ZIP selected for final publication
- **THEN** native selection, checksum enforcement, installation, activation, and persistent offline runtime behavior are verified without live fallback or a public download, while the package-owned published verifier remains available as a separate post-publication diagnostic.

#### Scenario: Source installation
- **WHEN** the source installer runs with an explicit writable destination
- **THEN** the resulting executable reports its version and runs the offline demo with an initially empty runtime cache.

#### Scenario: Native PowerShell installation
- **WHEN** the Windows bootstrap runs in stock PowerShell with a supported published version
- **THEN** it installs the verified native executable without Bash, a compiler, a checkout or a separate Dolt installation.

### Requirement: Verified release installation and update

Release packaging SHALL produce platform archives and SHA-256 checksums.

#### Scenario: Install verified release content
- **WHEN** a bootstrap or updater prepares to install an application release
- **THEN** Release installation and updates MUST verify checksums and expected archive
  paths before replacement. Ordinary executable replacement SHALL be atomic and
  durable on the supported native filesystem.
- **AND** Platform shell bootstraps SHALL
  resolve latest once to an explicit archive version or accept an explicit
  version, bound downloads and decompression, and extract only the single regular
  executable into private staging. Failures and handled interruptions before
  replacement MUST preserve an existing executable and remove temporary staging.
- **AND** The native Rust updater SHALL retain its full archive validation and
  explicit-version behavior.
- **AND** Windows running-executable updates SHALL preserve verified old bytes and record
  any multi-step replacement transition for recovery. Handled publication failure
  MUST restore the old executable path. Success MUST mean the installed path
  contains the validated replacement, even when cleanup of a displaced loaded
  image finishes after process exit.
- **AND** Multi-step replacement MUST NOT be described
  as a single atomic swap. Validation and cleanup MUST NOT execute a downloaded
  candidate. No reboot or elevated permission SHALL be required for installation
  in a writable user directory.

#### Scenario: Corrupted download
- **WHEN** a candidate update does not match the checksum manifest
- **THEN** installation fails and the previous executable remains unchanged.

#### Scenario: Latest changes during download
- **WHEN** latest metadata selects a version and the repository publishes another version before archive download
- **THEN** the bootstrap downloads the already-selected explicit version and verifies its selected checksum.

#### Scenario: Unsafe archive or destination
- **WHEN** an archive contains unexpected, duplicate or linked entries, or the destination executable is a symlink, reparse point or directory
- **THEN** the bootstrap rejects it without broad archive extraction or replacement of the destination.

#### Scenario: Running Windows executable updates itself
- **WHEN** the real installed Windows executable requests a verified update in its writable directory
- **THEN** the installed path contains the verified new executable before success is reported, the previous loaded image is cleaned up safely, and no candidate was executed to perform validation or cleanup.

#### Scenario: Windows replacement is interrupted
- **WHEN** a fixture interrupts a multi-step loaded-image replacement at a recorded publication boundary
- **THEN** recovery preserves a valid old or fully verified new installation and does not silently lose the original bytes or execute an unverified candidate.

### Requirement: Accurate operational documentation

Documentation SHALL describe cognition scope, commands, storage, permissions,
protocols, authentication, install/update and development workflow.

#### Scenario: Follow a maintained operating procedure
- **WHEN** the repository documents a supported installation or release operation
- **THEN** User
  installation instructions SHALL directly describe available commands without
  repository-visibility or future-readiness commentary. Native Windows defaults,
  PowerShell commands, supported filesystem guarantees and running-executable
  update behavior SHALL match the implementation.
- **AND** Verification records SHALL
  distinguish measured local behavior from observed external publication and
  installation results.

#### Scenario: Unpublished release
- **WHEN** a requested release version has not been published
- **THEN** installation reports the download failure and preserves an installed executable rather than silently choosing another version.

#### Scenario: Installation choices
- **WHEN** a user reads the README installation section
- **THEN** mise and native platform shell binary installation appear before source installation, with working command syntax and links to detailed platform and update instructions.

### Requirement: Package-owned memory runtime verification

The memory package SHALL own runtime provisioning and real Dolt integration
fixtures through native mise tasks. Required tests MUST fail when Dolt cannot be
provisioned or started. CI SHALL exercise the supported native release platforms;
the existing workspace coverage threshold and release archive contract SHALL remain.

#### Scenario: Missing test runtime
- **WHEN** a required integration check cannot obtain its pinned Dolt executable
- **THEN** the check fails with actionable diagnostics instead of skipping or substituting SQLite.

### Requirement: Native Windows release artifact

The release workflow SHALL build every Windows target in the release catalog,
currently `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`, from the same
prepared version commit as the other native targets in the release catalog and
include each ZIP and checksum in the complete staged candidate.

#### Scenario: Package Kuru for Windows
- **WHEN** the release workflow prepares a Windows target
- **THEN** Each ZIP SHALL contain exactly the
  flat regular members `kuru.exe`, `LICENSE` and `README.md`; the executable SHALL
  include its verified full Dolt bundle for that target.
- **AND** Target selection, expected
  executable names and formats SHALL have one authoritative catalog, and adding a
  Windows target to that catalog SHALL be the same change that adds its release
  build, staged acceptance and published verification jobs.
- **AND** The release SHALL
  retain strategy-only dispatch, conventional-commit version selection, automatic
  exact-commit recovery, immutable publication, and documentation deployment from
  the selected commit before the sole final public-release job.

#### Scenario: Windows artifact is missing or invalid
- **WHEN** any required Windows package or native packaged-runtime check fails for any catalog Windows target
- **THEN** candidate acceptance fails, final Pages deployment does not run, and no partial successful release is made public.

#### Scenario: Release run resumes
- **WHEN** an interrupted release is rerun after some target artifacts were prepared
- **THEN** recovery uses the existing planned version commit, verifies one core and one paired support archive for every catalog target in the candidate inventory and does not create another bump or overwrite published assets.

### Requirement: Package-owned published Windows verifier

The delivery package SHALL provide one native Windows verifier and mise task for
an exact published Kuru version and expected commit, parametrized by the Windows
target it runs on.

#### Scenario: Verify an already published Windows asset
- **WHEN** the delivery package evaluates a public Windows download
- **THEN** The verifier MUST use the ordinary
  `github:replygirl/kuru@VERSION` backend in isolated mise and user roots, with no
  inherited release token, provider credential, proxy, OAuth store, lock, or
  endpoint replacement.
- **AND** It MUST independently verify the published tag and commit,
  complete release asset inventory, checksum manifest, the selected target's
  Windows archive, selected installed executable, embedded Dolt executable, and
  bundled licenses, and MUST require that the installed executable's PE machine
  matches the target it verifies.

#### Scenario: Ordinary published installation
- **WHEN** the verifier runs with an exact published version, expected commit, checked-out asset manifest, native mise executable and a target matching the runner's native machine
- **THEN** it selects, installs, locates, and executes that version through mise without a custom endpoint, a compiler-built Kuru executable, or a separately installed Dolt

#### Scenario: Publication identity disagrees
- **WHEN** the tag, resolved commit, asset inventory, checksums, archive, installed executable, engine, or licenses disagree with the exact expected release for the selected target
- **THEN** verification fails rather than accepting mise installation alone as provenance evidence

### Requirement: Bounded published verification receipt

Published Windows verification SHALL bound command execution and output, await
owned cleanup, and emit a bounded JSON evidence receipt containing fixed safe
metadata only after isolated state has been removed. The receipt and its uploaded
artifact name MUST identify the verified target so receipts from different
Windows architectures in one release run never collide. It MUST parse Kuru
machine results from stdout without requiring stderr to be empty.

#### Scenario: Verification completes
- **WHEN** every release, installation, runtime, persistence, and cleanup check succeeds
- **THEN** the receipt records exact version, commit identity and target, digests, command milestones, durable session observations, bundled-runtime observations, and confirmed cleanup without raw child output or credentials

#### Scenario: Child emits informational stderr
- **WHEN** an otherwise successful Kuru command emits an informational first-run notice on stderr while retaining its JSON stdout contract
- **THEN** verification accepts the machine result and keeps only bounded failure diagnostics if a later check fails

### Requirement: Verified shell-support installation with legacy core compatibility

Current direct installers and the native updater SHALL verify and stage the selected release's target-paired shell-support envelope within the explicit installation root before changing the installed executable.

#### Scenario: Install shell integration files
- **WHEN** an install or update handles the shell support inventory
- **THEN** They SHALL publish only its exact versioned support directory before the binary, then update a stable owned Unix man file by checked regular-file publication only after confirmed executable replacement.
- **AND** They SHALL preserve the existing executable replacement receipt and report failed, uncertain or partial support publication without claiming a complete new installation. They MUST NOT modify shell profiles or unselected filesystem roots.
- **AND** The existing three-member platform executable archive and its strict validation SHALL remain unchanged, so previously published clients can still upgrade the executable within their size limits.
- **AND** New clients SHALL parse one bounded shell-support-format marker in the core README only after verifying the core archive; a verified unmarked historical README retains the legacy executable-only path, while a marked release requires its selected target's paired sidecar and malformed, duplicate or unsupported markers are rejected.
- **AND** Current release packaging and verification MUST require the supported marker in every new core archive.

#### Scenario: Support validation fails before binary publication
- **WHEN** the selected support envelope is absent where required, corrupt, oversized, or contains an unsafe member
- **THEN** the installer leaves the existing executable and support directories unchanged and reports the failed installation.

#### Scenario: Executable publication fails after support staging
- **WHEN** support files were verified and published but existing executable replacement fails or remains uncertain
- **THEN** the executable outcome follows its existing receipt, only exactly owned unreferenced support files may be cleaned, and the installer never reports a complete new installation.

#### Scenario: Stable man publication fails after binary success
- **WHEN** the new executable is confirmed but checked publication of the selected Unix `share/man/man1/kuru.1` fails
- **THEN** the installer reports a partial result and an explicit retry revalidates the executable and versioned snapshot before repairing that file, without claiming cross-file atomicity.

#### Scenario: A marked new release omits support assets
- **WHEN** a selected core archive has the supported README marker but its checksum manifest omits its target-paired shell-support envelope
- **THEN** the installer rejects the release before changing the installed executable rather than treating it as legacy.

#### Scenario: A new core has an invalid capability marker
- **WHEN** a release candidate's README lacks the required new-format marker, or a verified core has a malformed, duplicated or unsupported marker
- **THEN** release assembly or installation refuses it without weakening the three-member core archive inventory.

#### Scenario: Upgrade from an older strict reader
- **WHEN** an already-published v0.4.1 or v0.4.2 updater selects a release within its download and expansion limits
- **THEN** its unchanged three-member core archive remains acceptable. Missing shell assets are never reported as installed. A current verified installer or the new binary's pure local generation offers explicit repair.

#### Scenario: Upgrade past the original receiver limit
- **WHEN** a directly installed client through v0.13.1 encounters a core beyond its 128 MiB download or expansion limit
- **THEN** rejection preserves the existing executable. The verified v0.14.0 release MUST remain available within both old limits for each supported target so users can update through it to the larger release.
- **AND** the current verified bootstrap SHALL also install the larger release and its paired support directly. The actual previous release's own updater MUST continue to install each candidate during native acceptance.

#### Scenario: New direct installation
- **WHEN** a current Unix or Windows bootstrap installs a release with support envelopes into an explicit destination
- **THEN** the matching verified versioned support files and executable are present, and a cold offline Kuru conversation still works without a separate engine download.

### Requirement: Intel macOS installation refusal

The release catalog SHALL contain `aarch64-apple-darwin`,
`aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-gnu` and
`x86_64-pc-windows-msvc`, and SHALL NOT contain `x86_64-apple-darwin`.

#### Scenario: Start installation on an Intel Mac
- **WHEN** the installer evaluates the architecture of a macOS host
- **THEN** The
  shell bootstrap MUST refuse an Intel Mac, whether detected from a `Darwin`
  `x86_64` host that is not Rosetta-translated or selected with
  `--target x86_64-apple-darwin`, before any
  network request, with a non-zero exit and the message
  `kuru: Intel Macs (x86_64-apple-darwin) are no longer supported; v0.9.0 was the last release supporting them`.
- **AND** The refusal MUST leave an existing destination executable unchanged. Published
  releases up to v0.9.0 SHALL keep their `x86_64-apple-darwin` assets, and the
  installation documentation SHALL direct Intel Mac users to the v0.9.0 tag's own
  bootstrap with an explicit `--version 0.9.0`.
- **AND** A `Darwin` `x86_64` host whose
  `sysctl -n sysctl.proc_translated` reports `1` is an Apple Silicon Mac running a
  Rosetta-translated shell, and the bootstrap MUST select
  `aarch64-apple-darwin` for it.

#### Scenario: Intel Mac host runs the current bootstrap
- **WHEN** the shell bootstrap runs on a host whose `uname` reports `Darwin` and `x86_64` and whose `sysctl.proc_translated` is absent or `0`
- **THEN** it exits non-zero with the v0.9.0 refusal message, makes no download request and leaves the destination unchanged

#### Scenario: Rosetta-translated shell on Apple Silicon
- **WHEN** the shell bootstrap runs where `uname` reports `Darwin` and `x86_64` and `sysctl.proc_translated` reports `1`
- **THEN** it selects and installs the verified `aarch64-apple-darwin` archive

#### Scenario: Intel target is selected explicitly
- **WHEN** the shell bootstrap is invoked with `--target x86_64-apple-darwin` on any host
- **THEN** it exits non-zero with the same refusal message before any download

#### Scenario: Release catalog excludes Intel macOS
- **WHEN** the release catalog is queried for `x86_64-apple-darwin` or for the macOS `x86_64` platform
- **THEN** no target is found, and release assembly expects no Intel macOS archive

### Requirement: Exactly-once partitioned native test evidence

Native CI test suites that run in partitions SHALL run every test that libtest lists for every executable in the
built inventory exactly once across the partitions of one OS.

#### Scenario: Run a partition of the native suite
- **WHEN** a runner selects tests and records their results
- **THEN** Each partition MUST build the complete inventory for
  its scope, list every executable's tests, and run only the tests deterministically assigned to it with explicit
  exact-name selections that fit the native command-line limit. Libtest's announced count MUST equal each selection.
- **AND** Each partition receipt MUST record the source commit and tree, Cargo.lock digest, Rust, Cargo and coverage-tool
  identity, a digest of the profile environment, the inventory digest, the partition index and count, and each
  executable's listed and assigned test names. The receipt MUST store those name lists, hash them and upload them.
- **AND** An executable whose tests are not run on a host MUST be recorded with its reason and never omitted silently.

#### Scenario: A partition skips or repeats a test
- **WHEN** the assigned test sets for one executable overlap, or their union differs from that executable's listed tests
- **THEN** the merge fails naming the executable and writes no report.

#### Scenario: A selection runs a different number of tests
- **WHEN** libtest announces a test count that differs from the names selected for that invocation
- **THEN** the partition fails even if the executable exited successfully.

### Requirement: Receipt-agreement merge with a per-OS coverage gate

Each OS's partition evidence SHALL be merged on one Linux runner.

#### Scenario: Combine coverage evidence for one operating system
- **WHEN** a merge job inspects the receipts and profiles from the native partitions
- **THEN** The merge does not rebuild the inventory. Instead, N independently built partitions MUST agree. The merge MUST require a receipt for every partition index. It MUST require all receipts to be identical on source, tree, Cargo.lock, toolchain, profile environment, mode and
  inventory digest, and consistent with the OS label and the expected source commit.
- **AND** The profile environment is the
  named build and test process variables and cargo-llvm-cov's `show-env` coverage environment. Only the partition's
  target path and the merge-pool size `N` of a `%<N>m` specifier in the profile file name, which `show-env` derives from
  the host's available parallelism, MAY be replaced by fixed tokens before digesting.
- **AND** Every other value MUST be compared
  as written. Each partition MUST upload the neutralised environment whose digest its receipt carries. That environment
  MUST NOT contain credentials. The merge MUST refuse an uploaded environment that differs from its receipt's digest
  and, when two partitions' environments differ, MUST name every differing key.
- **AND** It MUST prove every executable's
  partitions disjoint and complete against its listed tests. Any missing, extra, mismatched or unverifiable receipt
  MUST fail the merge before any report exists.
- **AND** Each instrumented partition MUST export, per function instantiation,
  its main source file, group location and mapped and covered line sets, derived from its own llvm-cov export as
  llvm-cov derives line statistics.
- **AND** Before its receipt is written, that export MUST reproduce the partition's own
  cargo-llvm-cov `--summary-only` line figures exactly, per file and in total, and the receipt MUST carry the export's
  digest. For an instrumented OS, the merge MUST refuse a receipt without that digest or an export that differs from
  it.
- **AND** It MUST require identical source files, instantiations, group locations and mapped lines in every partition,
  union each instantiation's covered lines, and enforce at least 95% by cargo-llvm-cov's line metric: per file, the
  sum over instantiation groups of the most mapped and the most covered lines of any instantiation.
- **AND** This is the
  metric `mise run coverage` holds to `--fail-under-lines 95`. The merge MUST also require identical source-file and
  line sets in every partition's normalized LCOV, union their hit counts and write that OS's merged LCOV, whose
  unique-line figure is informational. No partition percentage may be averaged.

#### Scenario: A partition receipt is missing
- **WHEN** one partition index of an OS has no uploaded receipt
- **THEN** that OS's merge fails and produces no LCOV and no pass.

#### Scenario: Partitions were built from different inputs
- **WHEN** two receipts differ in source, toolchain, profile environment or inventory digest
- **THEN** the merge fails without merging any coverage.

#### Scenario: Merged coverage is below the gate
- **WHEN** the union of an instrumented OS's partitions covers less than 95 percent of its lines by cargo-llvm-cov's line metric
- **THEN** that OS's merge fails, and no other OS's result can satisfy it.

#### Scenario: A partition's line export does not reproduce its own summary
- **WHEN** the figures derived from a partition's line export differ from its cargo-llvm-cov `--summary-only` figures in any file or in total
- **THEN** the partition fails, naming the first mismatching files, and writes no receipt.

#### Scenario: A receipt lacks the line export digest
- **WHEN** an instrumented partition's receipt has no line export digest, or its uploaded export differs from that digest
- **THEN** that OS's merge fails and produces no report.

#### Scenario: Partitions ran on hosts with different CPU counts
- **WHEN** two partitions of one OS were built identically on runners whose available parallelism differs, so `show-env` reported `%3m` and `%5m` merge pools at different target paths
- **THEN** their profile-environment digests are equal and the merge accepts them.

#### Scenario: Profile environments genuinely differ
- **WHEN** two partitions' profile environments differ in any other value, such as `RUSTFLAGS`, a size-less `%m` profile file pattern or another file-name specifier
- **THEN** the merge fails naming every differing key with both values and writes no report.

#### Scenario: An uploaded profile environment misdescribes its receipt
- **WHEN** a partition's uploaded profile environment is missing or does not digest to its receipt's profile-environment digest
- **THEN** the merge fails before comparing receipts and writes no report.

### Requirement: Evidence-neutral seeded dependency cache

A partition MAY speed its build by importing cached dependency artifacts. It SHALL still create a fresh target and
import only allow-listed artifacts of non-workspace packages into it before its first build.

#### Scenario: Seed a new partition build
- **WHEN** a runner produces or consumes a dependency cache
- **THEN** It MUST NOT import
  workspace-crate artifacts, raw profiles, symbolic links or private state and supervisor directories. A missing,
  evicted or stale seed MUST only make the run slower and never cause a failure or change a receipt. Only the default
  branch SHALL export and save a seed, and it SHALL export only what an import would accept.

#### Scenario: The seed cache was evicted
- **WHEN** no seed is restored for a partition
- **THEN** the partition rebuilds its dependencies and produces the same receipts as with a seed, and its job ledger records the miss.

#### Scenario: A seed contains a workspace artifact or link
- **WHEN** the restored seed holds a workspace crate's output, a raw profile or a symbolic link
- **THEN** that entry is refused and counted, and Cargo builds the workspace crate itself.

### Requirement: Package-manager ownership refusal

Unix self-update MUST check exact resolved mise and Homebrew roots. Unix and Windows MUST recognize the resolved npm package layout. All managed installations SHALL refuse before network, build, staging or update-state effects and identify the manager and upgrade command. Preserve existing checked file, single-link, parent identity, user ownership and access checks for unmanaged Unix installations and existing Windows behavior outside npm.

#### Scenario: Managed release or source update

- **WHEN** either self-update mode runs from a resolved mise or Homebrew installation, including a symlink alias
- **THEN** it refuses with the owning manager's actionable command and leaves executable bytes, identity and inventory unchanged without release requests, source builds or update-state creation

#### Scenario: Unsafe unmanaged destination

- **WHEN** a non-manager installed object is a link, foreign-owned file, changed identity or is in a parent without replacement access
- **THEN** checked preflight refuses before self-update effects and preserves all existing objects

#### Scenario: Component boundaries and existing installations

- **WHEN** an ordinary checked user-owned installation has path components resembling but outside manager installation roots
- **THEN** it retains its verified release/source behavior without being falsely classified as package-manager-owned

#### Scenario: npm owns a Unix or Windows installation

- **WHEN** the running native executable resides in the matching resolved npm package
- **THEN** update and advisory paths identify npm and its upgrade command, including through an alias, without treating an environment variable or unrelated path resemblance as ownership

### Requirement: Review blocking work on shipped async paths

Ordinary lint and tooling SHALL reject a listed direct blocking call in shipped async source in the runtime, connectors, memory, platform and terminal app unless that statement carries a nonempty local reason. Checks MUST include Windows source and Kuru's checked filesystem operations, exclude test-only code and name each violation. Contributor guidance MUST document the audit, remedies and scope limits.

#### Scenario: New checked filesystem call

- **WHEN** a contributor adds an unreviewed listed call in host or Windows async code
- **THEN** the check reports its source and name even on a host where that target branch does not compile

#### Scenario: Local reason

- **WHEN** one statement has a review reason and another has an empty or missing one
- **THEN** the second statement fails independently and an enclosing scope cannot allow both

### Requirement: Bootstrap completion and progress

A compiler-free bootstrap SHALL bound release data and detect stalled downloads without a total download or decompression deadline. It MUST await the checked recovery helper's outcome before proceeding. A failed transfer, invalid frame or failed recovery MUST preserve the existing installation and its applicable recovery evidence.

#### Scenario: Large progressing archive
- **WHEN** a bounded release archive continues to arrive beyond the old total time limit
- **THEN** the bootstrap finishes downloading and checks its manifest, checksum and archive before replacing any executable

#### Scenario: Stalled release transfer
- **WHEN** a release transfer stops making progress
- **THEN** the bootstrap reports failure and does not install a partial result

#### Scenario: Windows recovery still running
- **WHEN** the trusted helper has not yet exited
- **THEN** the installer does not announce a result or begin another publication

### Requirement: Source update and notice progress

A native source update SHALL observe output from either stream even after its diagnostic prefix fills, pipe completion and owned cleanup advancement. Idle limits MUST bound stalled work without imposing a total build duration. A release notice SHALL bound read inactivity and response bytes. No progress event establishes a successful exit, artifact identity or publication.

#### Scenario: Long build

- **WHEN** successive output arrives inside each idle interval while total elapsed time exceeds one interval
- **THEN** the application waits for command completion and performs the same exit and artifact checks

#### Scenario: Quiet build

- **WHEN** a source build stops making progress before it exits
- **THEN** the application reports the stall, preserves process ownership through cleanup and does not publish an update

#### Scenario: Incremental notice

- **WHEN** a bounded notice arrives across multiple idle intervals with activity in each
- **THEN** the complete response is evaluated under the normal manifest rules

### Requirement: Verify clipboard reads in an isolated display

Linux jobs running the platform clipboard fixture SHALL provide an isolated virtual X display. Delivery SHALL keep test-only display programs out of installation and application startup.

#### Scenario: Concurrent native verification

- **WHEN** Linux verification exercises the clipboard
- **THEN** the fixture uses its own display and does not rely on a login desktop or another job's selection

#### Scenario: Missing display prerequisites

- **WHEN** a native verification environment lacks the required virtual display
- **THEN** the fixture fails visibly with the missing prerequisite instead of counting a skipped read as native evidence

### Requirement: Script-free installation of native npm packages

The delivery package SHALL produce `@replygirl/kuru` and distinct `@replygirl/kuru-<os>-<cpu>` packages from a complete verified release candidate. The launcher MUST pin each optional dependency to its own exact stable version. npm SHALL select only the matching native payload, which MUST equal the final release executable. The launcher MUST preserve arguments, standard streams, signals and exit status. Neither installation nor execution may require a lifecycle script or later download.

#### Scenario: Supported platform

- **WHEN** a person installs the wrapper with optional dependencies enabled
- **THEN** npm selects only the exact matching platform package, preserving executable bytes, and launch works offline with no extra network operation or process owner for Kuru's detached service

#### Scenario: Shared project lockfile

- **WHEN** a project generates a clean npm lock on one supported host and runs `npm ci` with optional dependencies on another
- **THEN** the same lock records every package by its own name and exact release version with OS, CPU and applicable libc constraints
- **AND** a fresh install downloads only the launcher and matching native tarball for Kuru without changing the lock

#### Scenario: Unsupported or incomplete installation

- **WHEN** a platform is unsupported, the native package is absent or the package identity differs
- **THEN** the launcher refuses with actionable guidance and never downloads or runs an unrelated program

#### Scenario: Inconsistent release candidate

- **WHEN** a platform archive is missing, substituted or inconsistent with the checked checksum manifest
- **THEN** assembly refuses to produce a complete npm candidate

### Requirement: Reviewed panic sites

Ordinary package lint SHALL reject unreviewed `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` and `unimplemented!` sites outside test code, including platform and delivery tooling. A retained site MUST have a statement-level expectation explaining its invariant. Repository checks MUST reject broader checked-in exemptions and CI MUST lint Linux, Windows and macOS source. The platform's existing unsafe-code boundary and the 95% coverage threshold MUST remain intact.

#### Scenario: A platform-specific unwrap is added

- **WHEN** a shipped branch compiled only on one supported OS adds a bare unwrap
- **THEN** a required lint check for that OS rejects the change, including inside audited interop code

#### Scenario: Test-only captures

- **WHEN** a test function, test-only module, integration target or code compiled only for test support uses a fixture assertion
- **THEN** that assertion is permitted without granting the same permission to shipped code or repository tools

#### Scenario: A suppression outlives its justification

- **WHEN** a manifest, module, item or command flag weakens a required lint, or a statement lacks a meaningful reason
- **THEN** the repository check identifies the policy violation
- **AND** ordinary lint rejects a stale expectation after its call is gone

#### Scenario: A lock was interrupted

- **WHEN** shared state may contain a partial update
- **THEN** the owner refuses unsafe reuse and reports failure or uncertainty through the existing path
- **AND** only state known valid after every intermediate operation may be recovered directly

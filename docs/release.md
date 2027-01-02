# Releases

Kuru releases use one manually dispatched workflow with a version bump as its
only input. The workflow validates the source, creates a signed version commit
when necessary, builds every supported native archive, generates Communiqué notes,
assembles the complete candidate, accepts it on Linux, macOS and Windows, deploys
documentation from that exact commit, and publishes the release only after those
gates succeed. A separate
post-publication Windows job then verifies the immutable public download.
The same workflow signs macOS and Windows executables before final packaging,
accepts Homebrew installation on its supported native targets, and updates the
dedicated tap after public promotion.
Pushes and tags do not start release publication or deploy documentation.

## One-time setup

Create a dedicated `kuru-release` GitHub App with repository **Contents: read and
write** and the automatically included **Metadata: read** permission. Disable
webhooks, request no organization or account permissions, and install the app
only on `replygirl/kuru`. Configure these repository Actions values:

| Name | Kind | Purpose |
| --- | --- | --- |
| `RELEASE_APP_ID` | Variable | Numeric ID of the dedicated app |
| `RELEASE_APP_PRIVATE_KEY` | Secret | App key used to mint a short-lived installation token |
| `ANTHROPIC_API_KEY_COMMUNIQUE` | Secret | Dedicated API key used only by release-notes generation |

The release preflight checks that `ANTHROPIC_API_KEY_COMMUNIQUE` is set. The
notes step passes that same secret to Communiqué as `ANTHROPIC_API_KEY`.
Keep the scoped repository secret name. No other provider secret is needed.
Keep credentials out of configuration files.

The app needs a narrow exception to the rule requiring a pull request before a
release version commit can reach main. Keep the separate rules requiring signed
commits and linear history and prohibiting deletion and force-push in place,
without an app exception. GitHub's `createCommitOnBranch` API signs the commit;
`expectedHeadOid` rejects a race if main moved after the checked revision.
The app token also allows normal push CI to run for the version commit.

Configure Pages to use GitHub Actions. Documentation builds and publishes through
the `build-docs` and `deploy-docs` jobs of `.github/workflows/release.yml` before
the public-release job.
The build job has `contents: read` and `pages: read`; only the deploy job receives
`pages: write` and `id-token: write`. There is no standalone Pages workflow.

Release notes run on Ubuntu with the delivery package's task-scoped Cocogitto
7.0.0 and Communiqué 1.19.0 pins. Native archive build jobs use only the Rust
packaging task and do not need the notes toolchain. Full maintainer tests and notes generation run on
Linux, Apple Silicon macOS or Windows x86_64. App installation does not require these tools.

## npm publisher setup

Before dispatch, confirm that the launcher and all five native packages
are public under the `@replygirl` organization. Each name has its own
trusted publisher.

| Package | Contents |
| --- | --- |
| `@replygirl/kuru` | Launcher |
| `@replygirl/kuru-darwin-arm64` | Apple silicon macOS |
| `@replygirl/kuru-linux-arm64` | glibc Linux Arm64 |
| `@replygirl/kuru-linux-x64` | glibc Linux x64 |
| `@replygirl/kuru-win32-arm64` | Windows Arm64 |
| `@replygirl/kuru-win32-x64` | Windows x64 |

npm
[requires an existing package](https://docs.npmjs.com/cli/v12/commands/npm-trust/)
for trust configuration. Register a new name only once, with explicit
authorization, outside the Release workflow. Use a public
`0.0.0-registration.0` prerelease tagged `registration` with a manifest,
README and license, no executable or lifecycle scripts. npm can also give
this initial version the `latest` tag. Release supplies the first stable
binary.

1. In the GitHub repository, configure an environment named `npm` for release
   from `main`. Grant Actions the ability to request an OIDC identity in the
   `publish-npm` job. The workflow already requests this permission.
2. In each package's npm settings, add a
   [GitHub Actions trusted publisher](https://docs.npmjs.com/trusted-publishers/)
   for owner `replygirl`, repository `kuru`, workflow filename `release.yml`
   and environment `npm`. Require that exact environment. The separate
   signing jobs must have no publishing authority for these packages.
3. Enable direct publication. The workflow needs no permission for standalone
   dist-tag changes and uses no stored npm token. Complete the first successful
   trusted publication for each name within npm's
   [two-day activation window](https://docs.npmjs.com/trusted-publishers/#trusted-publisher-configuration-expiry).
   Recreate an expired configuration in npm before retrying.

To check a configuration with 2FA, run `npm trust list PACKAGE --json`.
For a newly registered name without a trusted publisher, use
`npm trust github PACKAGE --repo=replygirl/kuru --file=release.yml --env=npm --allow-publish`.
Replace `PACKAGE` with its full scoped name. Verify the repository, file,
environment and direct publication permission with `npm trust list`.

Before the version commit, the plan checks each exact scoped package name,
version order and tags in the public registry. It ignores individual maintainer
logins because they do not establish workflow access. Only the dedicated npm
job requests a publisher identity. Each package's OIDC exchange verifies
that npm accepts the configured repository, workflow and environment.

## Native signing setup

Configure these Actions secrets and variables on `replygirl/kuru` before the next
release dispatch. Preflight rejects missing signing or tap settings before a
version commit is created. There is no unsigned-release fallback.

For macOS, maintain an active Apple Developer Program membership and export a
**Developer ID Application** certificate with its private key as a
password-protected PKCS#12 file. Include the issuing Developer ID intermediate
from [Apple PKI](https://www.apple.com/certificateauthority/) in the bundle.
Developer ID Installer is unnecessary for the
current standalone CLI archives. Prepare an App Store Connect **Team API key**
for notarization; Apple's Individual API keys cannot authenticate `notarytool`.
The Team key type is separate from individual Developer Program enrollment.
See [Developer ID certificates](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/)
and [Apple API keys](https://developer.apple.com/documentation/AppStoreConnectAPI/creating-api-keys-for-app-store-connect-api).

| Name | Kind | Purpose |
| --- | --- | --- |
| `MACOS_SIGNING_P12_BASE64` | Secret | Base64 encoding of exported certificate and private key |
| `MACOS_SIGNING_P12_PASSWORD` | Secret | PKCS#12 export password |
| `MACOS_SIGNING_IDENTITY` | Variable | Exact Developer ID Application identity |
| `APPLE_TEAM_ID` | Variable | Ten-character publisher Team ID |
| `APPLE_NOTARY_KEY_P8` | Secret | Team API key's P8 private key |
| `APPLE_NOTARY_KEY_ID` | Variable | Notarization Key ID |
| `APPLE_NOTARY_ISSUER_ID` | Variable | Notarization Issuer ID |

The macOS command embeds the [microphone purpose](https://developer.apple.com/documentation/bundleresources/information-property-list/nsmicrophoneusagedescription) for explicit dictation. The hardened runtime signature includes only the [audio input entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.device.audio-input). The person still controls operating system access. Native fixtures check the embedded description and the entitlements on a private ad hoc signature without opening a microphone.

The macOS job adds its temporary keychain to the runner's search list so
codesign can build the certificate chain. It requires exactly one valid identity
matching `MACOS_SIGNING_IDENTITY` in that keychain and signs by the matching
certificate fingerprint. If selection fails, the job lists the scoped signing
identities and their validity. Cleanup restores the prior search list.
The job signs a checked private executable
copy with hardened runtime and a secure timestamp, requires the configured
Developer ID team, submits a temporary ZIP, and requires Apple's `Accepted`
response. Temporary certificates, keys and the keychain are removed on exit.
Standalone CLI executables cannot have notarization tickets stapled; the archive
does not promise offline Gatekeeper acceptance. Offline bundled-memory acceptance
is tested independently.

For Windows, create an Azure subscription/Entra tenant and an **Artifact Signing
Public Trust** account/profile. US individuals are eligible after identity
validation; their Azure billing account must be Individual and match government
identification. Azure identity validation is independent of Apple enrollment.
Register `Microsoft.CodeSigning`, finish portal identity validation, and create
the certificate profile. See the [official quickstart](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart).

Create an Entra app/service principal with GitHub OIDC federation and grant
**Artifact Signing Certificate Profile Signer** at the selected profile. Configure
federation against the actual repository's GitHub OIDC subject, with audience
`api://AzureADTokenExchange`; do not assume an old subject format for a renamed
or newly created repository. No Azure client secret or Windows private-key export
is needed. See [Azure signing OIDC](https://github.com/Azure/artifact-signing-action/blob/main/docs/OIDC.md).

| Name | Kind | Purpose |
| --- | --- | --- |
| `AZURE_CLIENT_ID` | Variable | Federated app/service principal |
| `AZURE_TENANT_ID` | Variable | Entra tenant |
| `AZURE_SUBSCRIPTION_ID` | Variable | Signing subscription |
| `AZURE_SIGNING_ENDPOINT` | Variable | Selected region's signing endpoint |
| `AZURE_SIGNING_ACCOUNT` | Variable | Artifact Signing account name |
| `AZURE_SIGNING_PROFILE` | Variable | Public Trust certificate profile |
| `WINDOWS_SIGNING_SUBJECT` | Variable | Exact expected Authenticode certificate Subject |

The official Azure action requires a Windows x64 runner. Both natively built PE
architectures are signed there, with SHA-256 and RFC3161 timestamping; ARM64 then
executes the exact signed package on its native runner. Authenticode verification
requires `Valid`, the exact configured Subject and a timestamp certificate with
time-stamping usage. Signing establishes publisher integrity, but does not
guarantee immediate SmartScreen reputation. Linux tarballs need no mandatory OS
signing account and retain complete verified SHA-256 manifests.

Live Apple notarization and Azure Public Trust acceptance require a configured
release run. Local ad hoc signatures, fake signers and HTTP fixtures establish
implementation contracts; they do not establish live signing-service success.

## Homebrew tap setup and recovery

Initialize `replygirl/homebrew-kuru` with a `main` branch and the source-owned
README in `packages/kuru-delivery/support/homebrew`. Copy its `ci.yml` to the
tap's `.github/workflows/ci.yml` so formula PRs and main updates install and test
the selected public release on native Linux and macOS. Create a separate GitHub App
with Contents read/write and Metadata read, installed only on this tap, with
webhooks disabled and no organization/account permissions. Set
`HOMEBREW_APP_ID` (variable) and `HOMEBREW_APP_PRIVATE_KEY` (secret) on the source
repository. Keep the existing release app scoped only to `replygirl/kuru`.

Native staged legs generate the formula from the verified complete candidate,
install/test it with Homebrew, compare installed bytes after linkage fixups,
exercise offline persistent use and cleanup, and upgrade a genuine previous
published release when one exists. The formula pairs core and shell-support
resources; it has no source build, bottle or external engine dependency.

After release promotion, `publish-homebrew` reads the actual public tag, source
marker and complete immutable asset manifest. It uses the tap app to update
`Formula/kuru.rb` with the inspected blob SHA. Identical content performs no
write; rollback and different content at the same version fail. A conflicting
concurrent update fails rather than overwriting it. A tap failure leaves the
public release intact: rerun failed jobs on the original release run to repair
the tap, including after a response is lost.

Final native packages use immutable same-run artifact names containing the
selected version, commit and target. A retry validates and restores those bytes
instead of obtaining another signature timestamp. Expired artifacts, or deleted
artifacts whose successful upload is recorded in run history, fail with an
explicit recovery diagnosis. Retain/recover the original accepted packages;
never replace an immutable public asset with a newly signed rebuild.

## Choose and release a version

After review and merge, wait for the **CI** push run on the current `main`
commit to succeed, including its final `ci-gate`. Open Actions → Release →
Run workflow, select `main`, and choose the bump strategy.

| Bump | Behavior |
| --- | --- |
| `auto` | Derive the version from conventional commits since the last release |
| `major` | Explicitly advance the major version |
| `minor` | Advance the minor version |
| `patch` | Advance the patch version |

The repository's `cog.toml` makes `feat` a minor bump and other recognized
conventional types a patch bump. Breaking changes advance the major version
once it is nonzero. Cocogitto deliberately keeps automatic bumps within `0.y.z`;
use `major` when intentionally declaring `1.0.0`.

A release with no prior version tag starts from `0.0.0`. The initial feature
history therefore selects `0.1.0`. If that already matches the manifest, no
artificial version commit is created. The workflow rejects version downgrades,
invalid version output and conflicting release identities.

If main is already at its tagged release commit or prepared version commit,
dispatch reuses that version regardless of the selected strategy. New commits
after that point cause the chosen strategy to calculate a new version. Recover
an interrupted release by rerunning its existing workflow, especially when main
has since advanced; a fresh dispatch starts from the current main revision.

The dispatch plan can be reviewed from a clean checkout. Stamping then makes the
local version change:

```sh
mise run release:tool -- plan --bump auto
mise run release:set-version -- 0.2.0
```

The second command changes the checkout's workspace version and only the local
workspace package entries in Cargo.lock. It does not create a commit or tag.
Both commands run native Rust tooling from `packages/kuru-delivery`; no Python
runtime is involved.

## Validation and publication order

1. Verify the successful `ci.yml` push run for the exact dispatch SHA on
   `main`. Its current attempt must have a successful `ci-gate`. That gate
   covers quality, native tests, 95% workspace line coverage, installation
   and updates. A PR gate, merge group, manual CI run or older attempt cannot
   substitute for it. In parallel, refresh the RustSec database and scan
   that commit's `Cargo.lock` again because new advisories can appear between
   CI and release. Both jobs must pass before the workflow checks release
   prerequisites, calculates the version and verifies public npm prerequisites.
2. Stamp the workspace and local lockfile entries, then create the signed API
   commit with an expected-head comparison. If an earlier attempt created that
   commit, recover it by verifying its parent, release message and complete Git
   tree against the expected stamp. An unchanged version reuses the checked
   commit when it remains in main's history. Later main changes are excluded.
3. Run the quality jobs on that exact version commit; they must pass before
   building native archives
   on Linux x86_64/arm64, macOS arm64 and Windows x86_64 and arm64 MSVC,
   verifying each binary's version and bundled offline engine. The Windows builds
   use a static CRT and validate their PE imports against the allowed system
   DLLs. The Windows arm64 leg (`windows-11-arm`) first imports the source-built
   engine: the `dolt-windows-arm64` job calls `bundle-build.yml` at the version
   commit, which restores a pin-verified cached archive or builds it once on
   `ubuntu-latest` and fails unless it matches the committed pin, and the leg
   imports that artifact with `bundle:prepare --archive ... --offline`.
   The versioned cache also retains an origin receipt. The compiling job
   records its actual checkout, GitHub repository, run and attempt and the
   verified archive digest. A missing or inconsistent receipt triggers a
   rebuild. A later run carries the original receipt forward. It identifies
   a Kuru build of the exact bytes, even when a signed executable was reused.
   It makes no independent claim about upstream signing.
   macOS signs and notarizes a separate private copy; both Windows builds export
   private signing inputs to `sign-windows`, whose x64 runner signs and verifies
   both architectures before creating their final archives. Restored immutable
   native packages are revalidated and accepted without obtaining new timestamps.
4. Generate notes in a separate job with a read-only GitHub token, alongside final
   validation of the selected version commit. No release writes are available to
   that job. Its output is an artifact for publication, which still waits for
   validation and every native build.
5. Assemble one attempt-scoped candidate artifact without a release-write token.
   The delivery tool requires exactly one core archive and its paired shell-support
   archive per supported target, with checksum sidecars,
   generates `SHA256SUMS`, validates the bounded notes, and retains `dist/` plus
   `RELEASE_NOTES.md` for the remaining jobs. Invalid or incomplete inputs stop
   here without creating a tag, draft, or public release. The dedicated
   signer and verifier then check [signed candidate evidence](#signed-candidate-evidence)
   before native staging.
6. Accept the staged candidate natively on Windows x86_64, Windows arm64,
   Linux x86_64, Linux arm64 and macOS arm64 (the `verify-staged` matrix). In parallel, `build-docs` checks
   out the selected commit and builds and validates the site. On each Windows
   runner, run the ordinary mise installation route against simulated GitHub
   metadata that serves the exact staged ZIP for that runner's target; the arm64
   leg imports the same pin-verified engine input before compiling the
   acceptance task. The Windows check verifies candidate
   checksums and bytes, installation, activation, bundled Dolt, an offline
   conversation and durable reopen. It then repeats
   [previous-release update acceptance](#previous-release-update-acceptance)
   against the exact staged candidate, requested at its real version. On Linux
   and macOS, the leg verifies the target archive against `SHA256SUMS`,
   extracts it, runs the packaged cold offline runtime check with the extracted
   `kuru`, and runs the same previous-release update acceptance against that
   exact executable through
   `//packages/kuru-delivery:test:previous-release-update`. Each leg is a
   release-time sanity re-run of the check ordinary CI runs on its native-test
   platforms. The loopback mise fixture and the local release base given to the
   previous updater are not public downloads of the new release. A failure on
   any platform or in either path blocks `publish`.
   Signed targets also verify the exact staged publisher signature before runtime
   execution. The three Unix legs accept Homebrew install/test, payload equality,
   offline persistent use and a genuine previous-release Homebrew upgrade.
7. Run `deploy-docs` only after staged acceptance on every platform and
   `build-docs` succeed. Pages deployment and GitHub release promotion are separate service
   operations; this ordering does not claim they update atomically.
8. Run `publish` after the acceptance gates. It consumes the same candidate, rechecks
   those archives and existing `SHA256SUMS`, creates or reuses the immutable
   annotated tag, stages notes and release assets in a draft, verifies uploaded
   digests, and only then promotes the release. A matching complete published
   release is verified and reused without replacing notes or assets after a lost
   response. GitHub selects the latest release by version and date; recovering
   an older draft does not force it to become latest.
9. After GitHub publication, `publish-npm` reconciles the checked package
   set through [npm's trusted publisher](#npm-publication-and-recovery).
   A registry failure leaves the GitHub release available.

The Unix archives retain `kuru-VERSION-TARGET.tar.gz`; both Windows targets use
`kuru-VERSION-TARGET.zip` with exactly `kuru.exe`, `LICENSE` and `README.md`. All are published alongside `SHA256SUMS`. Users install through
mise or the package-owned
[shell](install.md#install-with-the-shell-bootstrap) and
[PowerShell](install.md#install-with-powershell) bootstraps, which resolve
latest to an explicit version and verify its checksum before replacement.
[Release directories](install.md#release-archives) also support HTTPS mirrors and
offline installation. The shell bootstrap checks logical tar members and bounds
decompression and fixed-member extraction; the native Rust updater retains its
raw-header validation. Windows ZIP paths require exactly three regular members.
No installer runs the candidate to validate it.

Release jobs inherit `MISE_LOCKED=1`, including nested package tasks. This keeps
tool installation from extending lockfiles after source validation. The whole
workflow also turns off mise's automatic installation (`MISE_EXEC_AUTO_INSTALL`
and `MISE_TASK_RUN_AUTO_INSTALL`), so every job installs its tools by name. The
bump and publish jobs install locked Rust/hk. The notes job adds only the
delivery package's Cocogitto and Communiqué pins (`setup:test-tools`). The docs
build installs the docs app's Node/npm pins (`setup:tools`) in a step of its own
before its documentation tasks start. Native build jobs install only Rust and set
`MISE_NO_HOOKS=1` to omit mise's repository-setup postinstall hook, since archive
construction does not create Git commits. Local Git hooks and the
release bump, publish, notes and docs jobs retain hk. Native archive subcommands
do not need the notes toolchain. Reusable quality and native-test workflows skip
hook setup and install only their scoped tools, with frozen locks.
Version preparation checks for tracked setup changes before stamping, and
the commit guard permits only Cargo.toml and Cargo.lock changes. An unexpected
file is reported by name and must be fixed in source rather than reset or included
in the version commit.

The native build and staged verification jobs can restore Cargo dependencies
from main CI. They use the installation job's cache for the same runner label,
or the native build cache on Linux arm64. The fixed Ubuntu 24.04 x64 builder
keeps its glibc floor and skips the rolling Ubuntu cache. Release never saves
to these caches. Each runner prepares its own verified Dolt and speech inputs
outside Cargo's target directory. A cache miss incurs a cold compile. A hit
still requires the selected commit, the usual checks on the exact package
and the same recovery rules for retained signed artifacts.

## Signed candidate evidence

The assembly job measures the final signed bytes and emits `release-predicate.json` outside `dist/`. It extracts each native executable through the existing archive checks. The exact compressed length, expected gzip or ZIP trailer and full SHA-256 digest identify the embedded archive. Ambiguous matches, excessive collisions or disagreements with the committed manifest stop the job. Native provisioning separately checks the expanded executable pin.

The `attest-candidate` job gets `contents: read`, `id-token: write` and `attestations: write`. Enable GitHub artifact attestations for this repository. The job uses no checkout, application compiler, stored signing key or registry access. The pinned action independently hashes all ten release archives and the manifest. The action issues two statements for those subjects.

- GitHub's standard build provenance identifies the hosted workflow and dispatch commit.
- The Kuru statement identifies the compiled version commit, version, embedded archives, pinned executables and the build receipt for the source-built engine. Upstream archive equality carries no upstream signature claim.

The read-only `verify-provenance` job checks the two exact bundles by artifact ID, including after a partial rerun. GitHub CLI enforces the repository, workflow, main ref, dispatch digest, hosted runner and predicate types. Delivery remeasures the candidate, requires the full signed subject set in each statement and compares the signed Kuru fields with the selected checkout. The checksum sidecars, notes and internal predicate file are outside the public inventory. A failure blocks staging and promotion without undoing any earlier release.

### Evidence required for a build-level assessment

Before making a public level claim, record the following against a real candidate using the [SLSA Build requirements](https://slsa.dev/spec/v1.2/build-requirements). No level is claimed here.

| Check | Evidence to retain |
| --- | --- |
| Build platform and consistent process | Successful hosted jobs for the dispatch, exact version checkout, protected workflow and each native package including signing or reuse |
| Provenance exists and describes production | Both bundles, the compiled commit's engine inventory, build receipt and matching hashes for every final file and the manifest |
| Authentic provenance | Successful GitHub verification, issuer and signer identity, authenticated source and run, plus a review of the builder trust boundary and fields supplied by Kuru |
| Distribution | [Public verification](install.md#verify-release-provenance) for the released files and public installation through mise with its normal verification settings |

Record the native staging and previous-release checks separately. The local workflow fixtures exercise measurement and policy. They cannot establish a hosted builder or public availability.

## Inspect local npm packages

Use the complete assembled directory, including its checksum manifest and
sidecars. This command creates a fresh output directory without publishing
anything.

```sh
mise run //packages/kuru-delivery:release -- npm --version VERSION --directory dist --output npm-candidate
```

Each `kuru-OS-CPU-VERSION.tgz` contains the verified executable under
`kuru-native`. The launcher in `kuru-VERSION.tgz` lists the five native
package names in `optionalDependencies`, all pinned to `VERSION`. Check each
`package/package.json` for the expected name and version. Native manifests
also restrict `os` and `cpu`, plus `libc` on Linux.
The signed release archives remain the source for executable verification.
The npm tarballs are separate delivery files.

On a supported Unix host, run `mise run //packages/kuru-delivery:setup:npm`
then `mise run //packages/kuru-delivery:test:npm` to test the pinned client.
These checks install fixtures from a private loopback registry and replay
one unchanged lockfile with `npm ci` across all five platform selections.
Each clean cache must fetch only the launcher and the matching platform
tarball. A musl selection gets only the launcher. After stopping the registry,
the fixture checks arguments, streams, status, signals and refusals offline.
It uses a temporary prefix and user configuration.

For the native check on a supported host, run the same `setup:npm` task.
Set `KURU_NPM_TEST_BINARY` to the absolute path of the **trusted** Kuru
build for this checkout, then run `mise run //packages/kuru-delivery:test:npm:native`.
The task prepares the pinned speech model and Dolt archive before compiling
the terminal test, including on Windows hosts with an empty build cache.
The fixture packages that executable, installs the launcher and matching
carrier with scripts disabled and checks the installed bytes. Once the
local registry stops, it checks the exit status, diagnostics and update
refusal, starts an offline demo with an empty engine cache, and opens
and closes the real terminal. The package client uses new configuration
and cache directories and receives no ambient registry credentials.

CI runs the check on each shipping platform. For staged acceptance, the
Release workflow instead supplies `KURU_NPM_RELEASE_DIR` (the absolute
candidate `dist` directory), `KURU_NPM_TARGET` and `KURU_NPM_VERSION`.
The host and checkout version must agree with the selection. The fixture
verifies the corresponding archive and builds the same two packages.
Neither route publishes to npm.

## npm publication and recovery

`assemble-candidate` creates six npm archives from the selected checked
release. It records each SHA-512 sum and passes the manifest SHA-256 and
immutable artifact ID separately to `publish-npm`. The publisher checks
the exact source checkout, input directory, manifest, version and file
inventory before passing a tarball to npm. It runs the pinned client with
scripts disabled in an empty working directory.

The publisher verifies each tarball's package name and version, then checks
all six public registry records before the first write and after each upload.
It uploads missing platform packages one at a time under their own
`latest` tags. When npm reports success, the next platform can start
while an earlier upload is still waiting to appear publicly. A mismatch,
unreadable record or previously confirmed version disappearing stops the
job. The job never repeats a write within a run.

All five platforms must appear together in a complete registry check
before the job downloads their tarballs concurrently without credentials.
It checks each size and SHA-512 against the prepared archive and reads all
six records again before publishing the launcher as `latest`. The job also
confirms the launcher record and download before reporting success. Reruns
repeat the download checks and skip matching uploads. Older
`native-PLATFORM` tags on the launcher remain untouched.

The publisher requests each current registry document with `?write=true`.
Each read has a 30-second limit. After the last platform upload, all
outstanding platform records share up to ten minutes of scheduled waits.
The job checks immediately, then waits 1, 2, 4, 8 and 15 seconds between
reads, followed by 30-second intervals. It polls only the missing records
and reads all six again once the last one appears. The launcher gets its
own ten-minute window. Each wait is logged.

If the npm client fails, the job suspends uploads. It checks all six
records immediately and after waits of 1, 2, 4 and 8 seconds. It can
continue only if the registry confirms that exact version. Earlier
acknowledged platforms still have to pass the full check.

npm can list a version before its tarball is available. When a download
fails for an optional dependency, `npm ci` can succeed without the binary.
Each download has a two-minute limit and must use the expected public npm
URL without redirects. For HTTP 404, 429 or server errors the job retries
only the affected downloads on the same schedule, allowing ten minutes of
waits for the native packages together and another ten for the launcher.
The check observes what the release runner can fetch from its location.

The pinned client sets a five-minute registry request limit. The job allows
six minutes between client diagnostics, including HTTP stage reports.
If npm goes quiet for longer, the job stops it and checks the registry.
The job reports startup failures, exit status, signals or inactivity and recognizes common
npm errors without copying raw client output or issuer URLs into the log.

- On an unconfirmed publish, check all six public registry records first.
  Several accepted platforms may still be missing. Wait until those
  versions appear before retrying. For an authentication error, check
  [publisher setup](#npm-publisher-setup) and package access. For a network
  or server error, check runner connectivity and registry availability.
  Then rerun the failed jobs of the **original** Release.
- If a download remains unavailable, check the exact public tarball URL
  from the registry record. Once it serves the expected bytes, rerun the
  failed job on the original run, even if the launcher is already public.
- Stop and investigate any mismatch in bytes, integrity, tarball URL or
  `latest` tag, or a launcher with missing platform versions. Never delete or
  replace a published version to complete the run. An older rerun refuses
  to publish over a newer release.

The public [release attestations](install.md#verify-release-provenance)
refer to the exact release archives, manifest and embedded engines. The
wrapper tarballs are a separate distribution. Because a Release dispatch
can precede its signed version commit, Kuru disables the npm client's
automatic provenance for the dispatch SHA. Registry integrity alone
cannot prove how a program was built.

For local verification, run `mise run //packages/kuru-delivery:setup:npm`
then `mise run //packages/kuru-delivery:test:npm:publish` on Unix. The
fixture uses the pinned client with a synthetic credential scoped to a
disposable loopback listener. It exercises package-specific OIDC exchanges,
overlapping metadata delays, delayed tarballs, partial success, a lost reply,
rejection of an older rerun, changed bytes and private error reporting
without sending any package to npm.

## Verify the staged candidate

Before publication, the Release workflow's `verify-staged` matrix downloads its
complete candidate on `windows-latest`, `windows-11-arm`, `ubuntu-latest`,
`ubuntu-24.04-arm` and `macos-latest`. Each
Windows leg invokes `//apps/kuru-tui:verify:staged-windows` with the exact
staged ZIP for its target (`x86_64-pc-windows-msvc` or
`aarch64-pc-windows-msvc`). `build` and `verify-staged` need the
`dolt-windows-arm64` engine-input job, so a failure there blocks every target's
build and staged acceptance, and therefore publication. The task resolves the pinned native mise executable before
clearing its child environment, then routes the ordinary
`github:replygirl/kuru@VERSION` backend through isolated loopback release metadata
in fresh user, project, configuration, cache, data, state and temporary roots.

The fixture serves the candidate's real ZIP bytes and checksum through the
simulated metadata, verifies what mise installs, and then runs and resumes an
offline demo conversation from empty Kuru and engine caches. It checks memory
status, history and sessions and compares the extracted Dolt executable and
licenses with `packages/kuru-memory/support/dolt-assets.json` at the selected
commit. The fixture, mise and Kuru children receive no token, provider
credential, proxy or public endpoint. Informational application stderr is
allowed; machine results remain JSON on stdout. This proves the exact staged
package through the native mise path, not availability or download behavior
from the public GitHub release.

The task then runs
[previous-release update acceptance](#previous-release-update-acceptance)
against the staged ZIP and its sidecar. Only its release resolver contacts
public GitHub, as described there; the workflow step passes its read-only
`GITHUB_TOKEN` for the release-listing requests only, so a shared runner's
anonymous rate limit does not fail the check.

## Update size transition

Keep v0.14.0, its checksum manifest and all matching cores and shell
support publicly available. It fits the 128 MiB download and expansion
limits in v0.13.1 and earlier and accepts up to 512 MiB as a client.
For a larger release, older direct installations can
[update through v0.14.0](install.md#updating) or rerun a current installer.

The release budget is 256 MiB for both the download and expanded inventory,
including documentation and tar padding. Signing and candidate checks use
the same limit. Candidate assembly also checks the npm publisher's 160 MiB
limit on each compressed tarball before promotion. For the first larger
release, verify that v0.14.0 is public on every supported target and that
its own updater installs the candidate on the native test platforms.

## Previous-release update acceptance

Updating Kuru must always be possible and must succeed; migrations exist so that
it does. As a floor under that policy, not a replacement for it, the previous
published release's own updater must install every candidate. Main CI runs `//packages/kuru-delivery:test:previous-release-update` natively on
the platforms where it runs native behavior tests: Linux x86-64, macOS Apple
Silicon, Windows x86-64 and Windows on Arm. Other published targets are built in CI but not
exercised by this check. The task requires `KURU_UPDATE_CANDIDATE_BINARY`, the
absolute path of the release-profile `kuru` built from the tree under test, and
outbound HTTPS to GitHub. It has no bundle-preparation dependency, because the
binary already embeds its engine.

The test packages the binary, and the five shell-support files it generates in
an isolated environment, as a local release directory for the host target.
Main's workspace version equals its latest published tag, so the candidate is
packaged under the next patch version. The previous updater is asked for
`X.Y.(Z+1)` while the installed binary still reports its built version `X.Y.Z`.
The updater binds the archive name and checksums, not the reported version, so
both versions are checked separately and the exact installed bytes are the
discriminating check. A branch whose workspace version is older than the latest
published tag fails release selection and must be rebased.

The previous release is resolved at run time from the public GitHub releases
list, scoped to the host target. Every stable release tag must be a canonical
`vX.Y.Z`; a stable release newer than the candidate, or the same version listed
twice, fails the check, and the candidate's own version is skipped. The
resolver walks the older stable releases from the greatest version down and
selects the first one whose asset listing names the target's archive
(`.tar.gz` on Linux and macOS, `.zip` on Windows). A release is skipped only when
its asset listing and its own `SHA256SUMS` agree that it does not publish that
archive; if either names the archive and the other does not, the check fails.
Drafts and prereleases are never inspected. The listing's pages are followed
through GitHub's `Link: rel="next"` header only while no carrier has been found,
and only to the exact next page on `api.github.com`; an unreadable page, an
empty named page or more than 100 pages fails the check instead of concluding
from a partial listing. If the connection to a listing page times out, the
resolver tries that same page once more. A second failure, an HTTP error or
a stalled response ends the check.

For the selected release, the resolver downloads its own `SHA256SUMS`, the host
target's archive and, when the release publishes one, that target's
shell-support envelope, and verifies each file against that manifest and
GitHub's asset digests before running anything. When no stable older release
carries the target, which happens on a target's first release, the check
passes without running an updater and prints one line to the job log:

```text
no predecessor for <target>: inspected vX.Y.Z, ... across N releases, all pages
```

It names every stable older release inspected, newest first, and the number of
releases on every listing page, drafts and prereleases included. That line is
the acceptance evidence for such a target; look for it in the log of the
`test:previous-release-update` step, or of the staged Windows acceptance task
that repeats the check. Until a release carries `aarch64-pc-windows-msvc`, the Windows on Arm CI
installation job and the first release's staged arm64 leg take this branch and
print `no predecessor for aarch64-pc-windows-msvc: ...`; that line, not an
updater run, is the first release's predecessor evidence for the target. If no
stable release older than the candidate exists at
all, the check still fails with `no published stable release precedes
v<candidate>`: the project's first release is not a target's first release.

An optional `GITHUB_TOKEN` is sent as a bearer token only on the release-listing
requests to `api.github.com`, each listing page included. Without it, those
requests are anonymous and can fail with `HTTP 403 rate limit exceeded` on
shared runner addresses; pass the workflow's `${{ github.token }}` with
`contents: read` to avoid it. Every download is anonymous, including each
`SHA256SUMS` fetched to inspect a release that lacks the target (bounded to
64 KiB and authenticated against its listed digest), and no Kuru or mise child
process receives the token.

The previous executable is installed into fresh isolated user, configuration,
cache, data, state and temporary roots. A support-aware previous release also
gets its own versioned support tree, and on Linux and macOS its stable man page,
as the installers lay them out. That release's own `kuru update` then runs
against the candidate directory. The check requires the exact replacement bytes
and the built version. An executable-only previous updater must leave no managed
support. A support-aware one must install the candidate's exact versioned
support snapshot, leave the previous tree unchanged and, on Linux and macOS,
publish the candidate's stable man page. The upgraded binary regenerates the
five support files, which must match the candidate's. Nothing is pinned, so each
change is checked against the release users actually have. The Release workflow
repeats the check against the exact staged candidate on every staged platform
before publication.

The Linux x86_64, Linux arm64 and macOS arm64 legs are an interim acceptance. Each checks its
`kuru-VERSION-TARGET.tar.gz` against the candidate's `SHA256SUMS`, extracts it,
and runs `//apps/kuru-tui:test:embedded-runtime` with `KURU_EMBEDDED_TEST_BINARY`
set to the extracted `kuru`, which packages, installs, updates and reopens that
exact executable with cold offline memory. It then runs
`//packages/kuru-delivery:test:previous-release-update` with
`KURU_UPDATE_CANDIDATE_BINARY` set to the same executable and the workflow's
read-only `GITHUB_TOKEN` for the release listing: the previous published
release's own updater must install those exact bytes. These legs do not yet
prove the mise installation route that the Windows leg proves, and the updater
check repackages the staged executable rather than serving the staged archive
itself. An app-owned Unix `//apps/kuru-tui:verify:staged` task is the follow-on
that closes this gap.

`deploy-docs` depends on every leg of this native check and the independent docs
build. The `publish` job depends on successful deployment, so a candidate, any
platform's acceptance, docs-build or docs-deployment failure leaves no public
Kuru release. If Pages deploys and final publication then fails, rerun the failed
publication work in the same Release run; the workflow does not claim that Pages
and GitHub Releases commit atomically.

After `publish` succeeds, `verify-published-windows` runs from the same selected
release commit as a two-leg matrix, `{windows-latest, x86_64-pc-windows-msvc}`
and `{windows-11-arm, aarch64-pc-windows-msvc}`, with `KURU_PUBLISHED_TARGET`
set to each leg's target. It invokes the delivery package's existing
`verify:published-windows` task with the exact version, expected commit and run
URL. It resolves the public tag and asset inventory, verifies checksums, installs
through the unmodified public mise route, and exercises a cold offline
conversation and durable reopen with the bundled engine. It verifies the runner's
own Windows target: the optional `KURU_PUBLISHED_TARGET` must equal the native
host target, and the installed executable's PE machine must match it. Its
cleanup-confirmed receipt, `published-windows-<target>-receipt.json`, records
that target and PE machine (`ARM64` on the arm64 leg) and, for the source-built
arm64 engine, each verified third-party notice; it is retained as the
`published-windows-<target>-<version>-<attempt>` Actions artifact.

This job has read-only repository permissions and no publication credentials.
A failed download or runtime check makes the release run fail visibly, while the
already published release remains unchanged. Publication and public-download
verification are separate results: staged acceptance cannot prove public
availability, and a later availability failure does not undo publication.
Rerun the failed job on the same Release run to retain its original version and
commit; do not dispatch another release or replace immutable assets to repeat
the check. The package task also remains available for manual diagnostics.

### Mixed versions across an update

The memory service owner and its clients may come from different versions while a
session started before an update is still running, because a client spawns the
executable at its path and an update can replace that file. Nothing here changes
the pinned protocol: the owner's starter token rides in the handshake hello,
which is not pinned, and needs no `PROTOCOL_MINOR` bump, so an updated command
gets no new "protocol is incompatible" refusal.

- A session started before the update has no cancelled-call retention. If it
  cancels a memory call on its only connection while an updated owner serves it,
  that owner retires at once and the session's next memory call fails. Restarting
  the session fixes it. This affects only sessions that were running before the
  update.
- An owner started by a pre-token client has no starter token and treats any
  authenticated attachment as reaching it, so a racing inspection command could
  retire it inside the starter's readiness polling. This exists only in the
  mixed case.
- An updated client that spawns a pre-token executable (a downgrade under a
  running client) passes the tenth service argument, which the old owner rejects;
  the client reports that the memory service exited before readiness.
- A starter from before the lifetime pipe can still launch an updated owner.
  The owner uses its startup silence check if the starter disappears before
  attaching. A downgrade while the starter runs can leave an older executable
  that rejects the new internal `--watch-starter` argument before readiness.
- The owner's open activity record is format 2 only, carrying its progress
  count and, on a failing open, the failing mark and reason; neither version
  reads the other's format. A client from before the progress-bounded readiness
  wait that spawns an updated owner rejects its format 2 record, shows only the
  open stages it observes itself and keeps its flat wait of one
  `startup_timeout_secs` from its start. An updated client that spawns an
  executable from before that change (a downgrade under a running client)
  rejects its format 1 record, so it never sees progress and gives up one
  `startup_timeout_secs` after spawn with `memory service readiness deadline
  exceeded`. It still reports an owner exit at once, but it cannot observe that
  owner's retirement or a failing open, so those end only at the owner's exit
  or the timeout.

## Notes model and configuration

`communique.toml` uses top-level `context` and `system_extra` plus `[defaults]`.
Kuru leaves the model, provider and endpoint unset. [Communiqué 1.19.0](https://github.com/jdx/communique/releases/tag/v1.19.0)
defaults to Claude Opus 5.6 (`claude-opus-5-6`) and calls Anthropic's native
Messages API. [Anthropic requires 30-day retention](https://platform.claude.com/docs/en/manage-claude/api-and-data-retention#model-specific-data-retention-requirements)
unless the organization qualifies for zero retention with this model.
Standard API accounts already meet the requirement. Check the default and
account requirements when upgrading Communiqué.

Kuru includes the complete frameworks, memory, sessions, authentication,
configuration and first conversation guides in the initial request. Each guide
carries its path and the exact release commit. Use those sources for current
behavior because older commits can describe superseded designs. Kuru allows
512 KiB (524,288 UTF-8 bytes) for the combined context, including the project
description, release identifiers, guides and any initial inventory. Generation
stops before calling Communiqué if that limit is exceeded. Communiqué adds
commit history and tool results separately.

Generation requires a clean checkout, including no nonignored untracked files,
because repository search can read those too. Ignored build outputs may remain.
The first release also includes the root commit inventory.
This matters because Communiqué's automatic first-release log uses `ROOT..HEAD`,
which omits the root commit itself. Notes are generated against the selected
commit before the remote tag is created; the context supplies the target version.
The native wrapper preserves complete generated Markdown in the notes artifact
after checking that it is a nonempty regular UTF-8 file of at most 100,000 bytes.
Word and bullet targets guide the writing; exceeding them does not discard the
draft or fail publication. Local fixtures exercise the pinned client's native
requests, replay of signed thinking blocks and tool results, failure cleanup
and complete output preservation. Inspect generated notes against the selected
source, including defaults, provider identities and configuration persistence.

See [Cocogitto versioning](https://docs.cocogitto.io/guide/bump.html),
[Communiqué configuration](https://github.com/jdx/communique/blob/v1.19.0/src/config.rs),
[model selection](https://github.com/jdx/communique/blob/v1.19.0/src/generate.rs)
and the [native Anthropic adapter](https://github.com/jdx/communique/blob/v1.19.0/src/providers/anthropic.rs).

## Recover an interrupted run

If the main CI check stops Release before planning, check the **push** run
on the dispatch SHA. Missing, ambiguous, in-progress, failed or cancelled
evidence stops the job immediately. Once CI and its gate have passed, rerun
the failed Release jobs. If another merge superseded the commit before the
version was created, wait for the new main push to pass and dispatch Release
again from `main`.

A failed run never deletes or retargets a tag, force-pushes a commit, or replaces
a published release. It can leave a checked version commit, an immutable tag,
or a partial draft. Recovery does not require copying a version or commit SHA.

In the existing Release run, prefer **Re-run failed jobs**. **Re-run all jobs**
also works while the candidate still passes the previous-release and npm
version checks. A newer stable release on GitHub or a newer npm version
blocks a full rerun. [GitHub preserves the original dispatch SHA](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs).
The workflow recovers the version commit even if its API response was lost.
Repeated build and notes uploads replace only that run's temporary workflow
artifacts. Later commits on main do
not enter the release. A completed publication returns its existing URL after
verifying the tag, source marker and published checksums; it remains unchanged.

For a GitHub API denial, use the operation name and HTTP status in the
failed job. For example, `create release tag reference (POST git/refs)`
with a 403 means GitHub rejected the tag reference write. Check the repository rules
and the permissions of the job that made that request. A failure in
`publish` stops the run before `publish-npm` can use npm trusted publishing.
Avoid making another tag or changing credentials based on the status alone.

A tag pointing to another commit, an unrelated first commit after the original
base, an unrelated draft, or a draft asset with a mismatched digest stops the run.
Matching draft assets are retained, missing assets are uploaded, and publication
occurs only after the draft is complete. A corrupted draft needs maintainer
inspection; the workflow will not delete it. For a partial draft, rerunning only
the failed jobs also retains the original build artifacts rather than rebuilding.

A rerun repeats the workflow file of the original dispatch SHA. It recovers a
transient failure, such as a download outage, but not a fault in the workflow
itself, such as a tool that no step installs. `notes` and `build-docs` both
precede documentation deployment and publication, so such a fault in either
deploys and publishes nothing, although the version commit may already be on
main. Fix the fault on main through a reviewed change, then dispatch a new
release. That run starts from the current main revision, so it may select a
new version.

If publication succeeded and only documentation failed, rerun `build-docs` and
`deploy-docs` on that existing Release run in the Actions UI. They reuse the
released commit SHA. Do not dispatch a separate docs workflow or cut another
release just to redeploy documentation. The initial site also waits for the first
authorized release.
Each docs build uses an artifact name for that run attempt. The deploy job uses
the successful build's recorded name, so rerunning only deployment uses the same
artifact. If that artifact has expired, rerun the docs build and deployment jobs.
The workflows themselves are implemented and tested without dispatching a live
release during development.

# Installation & updates

Choose a release installer or [build from source](#build-from-source). Kuru includes its verified full-Dolt engine and licenses. Check [supported platforms](#supported-platforms) if you’re unsure which installer to use.

<!-- @include: ./first-conversation.md#quick-install -->

Once `kuru --version` prints a version number, [connect your provider](./first-conversation#connect-a-provider). Already installed? [Update Kuru](#update-deliberately).

## Install with mise

With [mise](https://mise.jdx.dev/getting-started.html) installed and activated:

<!-- @include: ./first-conversation.md#command-mise -->

This installs the native executable and selects it globally. Omit `-g` for a project-local selection. To install and activate an exact release, replace `VERSION` in the examples below with a full `major.minor.patch` version from [releases](https://github.com/replygirl/kuru/releases) that includes your platform's archive:

```sh
mise use -g github:replygirl/kuru@VERSION
```

Mise applies a release-age cooldown when resolving latest; a full `major.minor.patch` pin also lets you select a newly published release. `mise install github:replygirl/kuru@VERSION` downloads the version without selecting it. Use `mise exec github:replygirl/kuru@VERSION -- kuru` to run that version explicitly.

Before publication, each release's exact Windows package is tested through native mise on Windows, including its bundled Dolt runtime and reopening a saved offline conversation from empty application and engine caches. Installation still needs no compiler or separate database.

Ordinary Kuru commands start or attach to a private per-project memory service from the installed executable. It is not registered as an operating-system service, requires no separately installed database daemon, and exits once clients and accepted work have drained.

## Install with Homebrew

On Apple Silicon macOS or Linux ARM64/x86-64:

<!-- @include: ./first-conversation.md#command-brew -->

The [dedicated Kuru tap](https://github.com/replygirl/homebrew-kuru) installs the
native release executable, bundled Dolt, licenses, four shell completions and
manual page. It requires no Rust compiler or separate database. Linux needs a
glibc compatible with Ubuntu 24.04; Intel macOS is unsupported.

Use [Homebrew for upgrades](#update-deliberately). `kuru update` refuses Homebrew-owned installations before download or staging.

## Installing a release packaged for npm

Install `@replygirl/kuru` with optional dependencies enabled. npm downloads
the launcher and just one native archive for your platform. On Unix, use a
supported Node.js release with `process.execve`, such as Node.js 24 or 26.

To check availability, run `npm view @replygirl/kuru@latest version bin`.
A CLI release lists `kuru` under `bin`. If you see only a registration version,
use one of the other installation methods below.

<!-- @include: ./first-conversation.md#command-npm -->

To pin a project dependency, use `npm install --save-exact @replygirl/kuru@VERSION`.
Replace `VERSION` with the published stable version. Launch the installed `kuru` command
from a package script. npm selects the native package for Apple silicon macOS,
glibc Linux on x64 or Arm64, or Windows on x64 or Arm64. Intel macOS and musl
Linux have no native npm package.

For a shared project, add only `@replygirl/kuru` to `package.json`. The launcher
pins each platform package, such as `@replygirl/kuru-linux-x64`, to the same
release version in `optionalDependencies`. Commit `package-lock.json` with all
five entries. On each machine or CI runner, use `npm ci --include=optional`.
npm uses the OS, CPU and Linux libc to select the binary.

If your lock still contains aliases such as `npm:@replygirl/kuru@0.13.0-linux-x64`,
update the launcher in a clean checkout with the project install command above
and commit the refreshed lock. Existing locks keep their original versions.

The launcher passes the original arguments and terminal streams to the release
executable. Installation uses no lifecycle script. No executable download is
needed at launch. If npm omitted the native package, reinstall with
`--include=optional` on the destination platform. Avoid copying `node_modules`
between different platforms.

## Install with the shell bootstrap

On macOS or Linux:

<!-- @include: ./first-conversation.md#command-unix -->

The bootstrap installs the latest release into `~/.local/bin`. Add that directory to your shell configuration's `PATH` for future terminals. Installation uses Bash 3.2 or newer, curl, tar, gzip, and either `sha256sum` or `shasum`, plus standard system utilities; no Rust toolchain is required.

Downloads can take longer than a minute. The installer allows 15 seconds to connect and stops a transfer if curl reports a rate below one byte per second for 60 seconds.

To choose a version and destination:

```sh
curl -fsSL https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.sh -o /tmp/kuru-install.sh
bash /tmp/kuru-install.sh --version VERSION --install-dir "$HOME/.local/bin"
```

`KURU_INSTALL_DIR` also sets the destination; the CLI option takes precedence. The installer resolves latest once to a specific version, verifies the archive checksum, and stages the executable before replacing it atomically. It does not run the candidate during installation. It rejects symlink or directory destinations. Failures and handled interruptions before replacement preserve the existing executable.

Kuru opens in the current directory or in the directory selected with `-C`. Built-in file tools and automatic configuration and prompt discovery exclude Kuru’s private data directory.

## Install with PowerShell

In stock Windows PowerShell 5.1:

<!-- @include: ./first-conversation.md#command-windows -->

The default destination is `$env:LOCALAPPDATA\Programs\kuru\bin`. Add it to your user `PATH` for future terminals. Installation uses stock PowerShell/.NET facilities and needs no separately installed compiler, Dolt server or MSVC redistributable. It loads PowerShell's own Management and Utility modules directly from `$PSHOME`, so a fresh Windows profile does not search every installed module before the first stage.

The PowerShell installer allows 15 seconds for a response and for each subsequent read. It waits for any trusted recovery helper to exit before continuing an interrupted update.

To select a release and destination, download the script first:

```powershell
irm https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.ps1 -OutFile "$env:TEMP\kuru-install.ps1"
& "$env:TEMP\kuru-install.ps1" -Version VERSION -InstallDir C:\Tools\kuru\bin
```

Replace `VERSION` with a version from [releases](https://github.com/replygirl/kuru/releases). `-InstallDir` overrides `KURU_INSTALL_DIR`; use an ordinary directory on a local drive. `-ReleaseBase` overrides `KURU_RELEASE_BASE` and accepts an HTTPS version directory or a [local release directory](#release-archives-and-mirrors) with the Windows files. A custom base requires `-Version`.

The bootstrap freezes latest to an explicit version, verifies the ZIP checksum and its exact three regular members, then publishes `kuru.exe` from private staging. It refuses reparse points, extra hardlinks and ambiguous names. It does not execute the downloaded candidate for validation. A private `.kuru-update` directory beside the executable coordinates installation and recovery.

The script selects the Windows target from the machine the operating system reports, never from `PROCESSOR_ARCHITECTURE` or `PROCESSOR_ARCHITEW6432`, so it installs `x86_64-pc-windows-msvc` on x64 Windows and `aarch64-pc-windows-msvc` on Windows 11 on Arm. Run it from 64-bit stock Windows PowerShell 5.1. An explicit `-Target` must equal that native target: requesting the x64 build on Arm, or the Arm build on x64, fails with `Requested target ... does not match the native machine target ...`, naming the native target, before anything is downloaded. The downloaded `kuru.exe` must carry the native PE machine. A release that has no archive for the native target fails with `Release vVERSION publishes no TARGET archive; nothing was installed.`; releases before Windows on Arm support publish only the x64 ZIP.

## Shell completions and manual

When the release includes a [shell support archive](#release-archives-and-mirrors), the shell and PowerShell installers verify it alongside the executable archive. They place Bash, Zsh, Fish and PowerShell completions and the manual in `INSTALL_DIR/share/kuru/VERSION/TARGET/`. On Unix the stable manual is `INSTALL_DIR/share/man/man1/kuru.1`.

To activate completions, follow the [instructions for your shell](https://github.com/replygirl/kuru/blob/main/docs/install.md#shell-completions-and-manual-page). The installers leave your profile alone. Reload completions after an update finishes. If an older updater replaced only the executable, rerun the current installer in the same directory to install matching support files.

## Supported platforms

| System                           | Architecture  | Target                      |
| -------------------------------- | ------------- | --------------------------- |
| macOS                            | Apple Silicon | `aarch64-apple-darwin`      |
| Linux                            | ARM64         | `aarch64-unknown-linux-gnu` |
| Linux                            | x86-64        | `x86_64-unknown-linux-gnu`  |
| Windows 10 version 1809 or newer | x86-64        | `x86_64-pc-windows-msvc`    |
| Windows 11 or newer              | ARM64         | `aarch64-pc-windows-msvc`   |

Linux archives are built on Ubuntu 24.04 and need a compatible glibc. Linux support uses GNU targets; musl targets are not supported. The shell bootstrap's `--target` overrides host detection for supported tar targets. PowerShell uses the ZIP for the native Windows machine and accepts only that target as an explicit `-Target`. Windows on Arm requires Windows 11 because the installer's stock .NET Framework 4.8.1 runs natively on Arm64 only there; x64 keeps the Windows 10 version 1809 floor. Windows 10 on Arm is not supported.

Intel Macs (`x86_64-apple-darwin`) are not supported after v0.9.0, and the current shell bootstrap refuses them before downloading anything. On Apple Silicon, a Rosetta-translated shell reports `x86_64`; the bootstrap detects the translation and selects `aarch64-apple-darwin` instead. To install v0.9.0 on an Intel Mac, use that tag's own bootstrap with an explicit version:

```sh
curl -fsSL https://raw.githubusercontent.com/replygirl/kuru/v0.9.0/packages/kuru-delivery/support/install.sh | bash -s -- --version 0.9.0
```

## Release archives and mirrors

Release archives use `kuru-VERSION-TARGET.tar.gz` for macOS/Linux and `kuru-VERSION-TARGET.zip` for both Windows targets (`x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`), alongside `SHA256SUMS`. Archives contain the executable, `LICENSE` and `README.md`. To use a mirror, pass its HTTPS version directory and an explicit version:

Archive size depends on release and target. For example, the v0.9.0 release
assets published on 2026-09-25 ranged from about 45 to 49 MiB compressed.
That is a dated example of complete release-archive downloads, not the
installed executable or the expanded engine cache; use the current [release
assets](https://github.com/replygirl/kuru/releases) for the selected target.

```sh
bash /tmp/kuru-install.sh --version VERSION \
  --release-base https://github.com/replygirl/kuru/releases/download/vVERSION
```

For offline installation, put the matching release archive and `SHA256SUMS` in one local directory. When the release includes shell support, add `kuru-VERSION-TARGET-shell-support.tar.gz` (or `.zip` on Windows) for the same target. Older releases without shell support need only the core archive and checksums.

```sh
bash /tmp/kuru-install.sh --version VERSION --release-base /path/to/release-files
```

`KURU_RELEASE_BASE` sets the same option; the CLI overrides it. A custom base requires `--version` and is used directly. Remote downloads and redirects require HTTPS. Checksums are verified before extraction, and downloads and expanded output have size limits. Checksums detect corruption; choose a release source you trust.

## Verify release provenance

For a release that includes GitHub attestations, download the [archive](https://github.com/replygirl/kuru/releases) and `SHA256SUMS`. Choose its successful [Release run](https://github.com/replygirl/kuru/actions/workflows/release.yml) on main. In the commands below replace `RUN_ID`, `VERSION` and `ARCHIVE` with the numeric ID from the run URL, the version without `v` and the downloaded filename.

```sh
gh run view RUN_ID --repo replygirl/kuru --json headSha --jq .headSha
gh api repos/replygirl/kuru/commits/vVERSION --jq .sha
```

The first result identifies the workflow dispatch. The second is the version commit Kuru compiled. Substitute the first for `DISPATCH_SHA` and run both checks with a current [GitHub CLI](https://cli.github.com/manual/gh_attestation_verify).

```sh
gh attestation verify ARCHIVE --repo replygirl/kuru --signer-workflow replygirl/kuru/.github/workflows/release.yml --source-ref refs/heads/main --source-digest DISPATCH_SHA --deny-self-hosted-runners
gh attestation verify ARCHIVE --repo replygirl/kuru --signer-workflow replygirl/kuru/.github/workflows/release.yml --source-ref refs/heads/main --source-digest DISPATCH_SHA --deny-self-hosted-runners --predicate-type https://github.com/replygirl/kuru/attestations/release/v1 --format json
```

Repeat for `SHA256SUMS`. Require success and check that the second command's `verificationResult.statement.predicate` has the expected `version`, `dispatch_sha` and `compiled_sha`. For your target, compare the `engines` entry with `packages/kuru-memory/support/dolt-assets.json` at that compiled commit.

GitHub verifies the signing workflow and file digest. Kuru reports the embedded archive match, the executable pin and whether the archive matched upstream bytes or a recorded Kuru build. This does not authenticate upstream signatures, certify the code or replace platform signature checks. Kuru's offline installation, startup and update paths require no extra verifier. Older releases can lack attestations.

## Build from source

Install mise, a C compiler for the legacy SQLite importer, and standard platform build tools, then:

```sh
git clone https://github.com/replygirl/kuru.git
cd kuru
bash scripts/install.sh --source
```

On Windows, install Visual Studio C++ Build Tools and the Windows SDK, then run this from the checkout:

```powershell
& .\scripts\install.ps1 -Source
```

The source installer prepares the pinned Rust toolchain and verified engine archive through package-owned mise tasks. It installs the complete executable into `~/.local/bin` on macOS/Linux or `$env:LOCALAPPDATA\Programs\kuru\bin` on Windows. Add that directory to your `PATH` if needed.

To choose another destination:

```sh
KURU_INSTALL_DIR="$HOME/.local/bin" bash scripts/install.sh --source
```

On Windows, use `& .\scripts\install.ps1 -Source -InstallDir C:\Tools\kuru\bin`. Release-selection options do not apply to source builds. The Windows task builds the explicit MSVC target with a static C runtime. Like the release installer, the checkout entrypoint loads PowerShell's own Management and Utility modules directly from `$PSHOME` before its first command, so a fresh Windows profile does not search every installed module.

The source installer builds the locked release profile for the current host and replaces the executable atomically. It refuses a symlink or directory at the destination and uses the current checkout revision. From a configured maintainer checkout, `mise run install` performs the same source installation. Source installation prepares only its required tooling; it does not require the full maintainer setup.

### Prepare engine build inputs

Ordinary mise build tasks prepare the Dolt archive and the English speech model automatically. For an offline build, import both files into the same cache before compiling.

```sh
mise run //packages/kuru-memory:bundle:prepare -- \
  --target x86_64-unknown-linux-gnu \
  --archive /absolute/path/to/dolt-linux-amd64.tar.gz --offline
mise run //packages/kuru-connectors:speech:prepare -- --archive /absolute/path/to/ggml-tiny.en-q5_0.bin --offline
```

Select the Dolt archive for your target from `packages/kuru-memory/support/dolt-assets.json`. Every target uses the same model from `packages/kuru-connectors/support/speech-model.json`. Imports receive the same size and checksum checks as downloads.

Use the same absolute `KURU_DOLT_BUNDLE_DIR` for preparation and compilation. Set `KURU_DOLT_BUNDLE_OFFLINE=true` to prevent either task from downloading missing inputs. Prepare the Rust toolchain and Cargo dependencies before going offline.

Cargo verifies and embeds both local inputs. Prepare them before a direct Cargo build. See the [developer build-input guide](https://github.com/replygirl/kuru/blob/main/docs/development.md#bundled-engine-build-inputs) for explicit target builds and mirrors. Installed Kuru extracts its bundled engine locally, so a first offline demo conversation needs no build cache or compiler.

## Updating {#update-deliberately}

Choose the method that installed the copy of Kuru you run. Check the result with `kuru --version`.

<ExampleSwitch kind="install">

<template v-slot:mise>

For a global install that tracks the latest release, use mise.

```sh
mise upgrade github:replygirl/kuru
```

For an exact pin, select the new version with `mise use -g github:replygirl/kuru@VERSION`.

</template>

<template v-slot:brew>

Update the tap and upgrade the installed formula with Homebrew.

```sh
brew update
brew upgrade kuru
```

</template>

<template v-slot:npm>

Use npm to upgrade a global installation on Unix or Windows.

```sh
npm install -g @replygirl/kuru@latest
```

For a project dependency, [pin the new version](#installing-a-release-packaged-for-npm) in that project.

</template>

<template v-slot:unix>

For the latest release, rerun the [shell installer](#install-with-the-shell-bootstrap) in the same installation directory. With the default location, run this command.

<!-- @include: ./first-conversation.md#command-unix -->

To choose a specific version, see [direct updates](#direct-updates).

</template>

<template v-slot:windows>

For the latest release, rerun the [PowerShell installer](#install-with-powershell) in the same installation directory. With the default location, run this command.

<!-- @include: ./first-conversation.md#command-windows -->

To choose a specific version, see [direct updates](#direct-updates).

</template>

</ExampleSwitch>

Use the owning package manager for managed installations. On Unix, `kuru update` recognizes mise and Homebrew by resolved path, including aliases. On Unix and Windows it recognizes the native package behind the npm launcher. It refuses both source and release updates before any build, download or replacement and names the manager's upgrade command.

### Direct updates

**Upgrading a direct installation from v0.13.1 or earlier**

The old updater rejects a download or expanded archive above 128 MiB.
A size error leaves the existing executable in place. The simplest way to
get the latest release is to rerun the current [shell installer](#install-with-the-shell-bootstrap)
or [PowerShell installer](#install-with-powershell) with the same install
directory.

To use the native updater for a larger release, first install v0.14.0.
This is the last release built to fit the old limit. Wait for each command
to succeed and check that `kuru --version` reports `kuru 0.14.0`.

```sh
kuru update --version 0.14.0 --release-base https://github.com/replygirl/kuru/releases/download/v0.14.0
kuru --version
```

**Selecting a release for a direct installation**

From v0.14.0 onward, select the release you want in one step. You can also
rerun the current installer to install the latest release.

```sh
kuru update --version VERSION --release-base https://github.com/replygirl/kuru/releases/download/vVERSION
```

Replace `VERSION` in both places with the desired version. This command also works in PowerShell; a local release directory also works. The updater validates the archive in Rust and replaces the running executable. It keeps the running executable's target, so an x64 `kuru.exe` running under emulation on Windows on Arm keeps updating to x64 builds. No compiler or interpreter is required. Updates are explicit; Kuru does not install background updates.

On macOS and Linux, the native updater records checked replacement evidence
beside the installation before preparing either image. An ordinary later Kuru
invocation automatically reconciles a pending update before loading configuration
or opening memory; recovery notices and retained-evidence refusals go to stderr.
A confirmed replacement finishes forward and removes its displaced copy. Recovery
never opens memory or rolls back a possibly published new version. Unknown or
changed files remain untouched. A settled update leaves no backup executable.

If a pending update still has an installed Kuru, run that executable once before
rerunning the shell installer. If the installed name is missing, the installer
preserves the pending directory separately and installs only your requested
release; it does not execute or restore the retained backup. The shell installers
check again before replacement but do not share the native transaction lock.
An already-running Linux Kuru keeps self-launching its own mapped build for memory
services after its installation pathname is replaced.

On Windows, a verified copy of the current running executable performs publication and records its result before success is reported. It waits for the original process to exit before deleting the displaced image. The trusted helper stays in a private cache for recovery. Close other old Kuru instances if cleanup remains pending, then rerun the normal PowerShell installer. It reconciles the receipt even if an interrupted update left `kuru.exe` absent, and refuses an unknown occupant at that path. `-Recover` performs recovery alone.

An older release installed over a Windows development build larger than 128 MiB may reject the previous helper on its next update. Close old Kuru processes and run the current PowerShell installer with `-Recover` and the same `-InstallDir`. After it verifies the installed image and clears the completed receipt for the oversized helper, retry the update.

### Source updates

For a source installation, select the desired revision and install again, or run:

```sh
kuru update --source /path/to/kuru
```

The native updater waits for the selected build to finish. It stops a stalled
command after 30 minutes without output or a pipe closing. A longer build
can finish as long as it keeps making progress. The separate background
release check also waits while its bounded manifest is arriving.

The native Unix source updater builds through the selected checkout's package-owned
mise task and copies its verified output without executing it or modifying Cargo
hardlinks. Ctrl-C waits for that same owned build and its children, or an already
started installation transaction, to settle before exit. The source first-install
script still runs its installed `--version` smoke check after publication.

## If the first launch fails

For a doctor result, a refused operation or a display problem, start with
the [troubleshooting index](./troubleshooting).

| Symptom                                               | Next step                                                                               |
| ----------------------------------------------------- | --------------------------------------------------------------------------------------- |
| `kuru` is not found                                   | Activate mise or add the installation directory to `PATH`.                              |
| A new release is missing from mise's latest selection | Select its full version with `github:replygirl/kuru@VERSION`.                           |
| ChatGPT is not authenticated                          | Run `kuru login`, or use `kuru login --device`; see [authentication](./authentication). |
| A release cannot be downloaded                        | Check the version and release directory against the available release assets.           |

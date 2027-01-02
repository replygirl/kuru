# Installation and updates

Kuru ships native executables for Apple Silicon macOS, Linux on arm64 and x86-64,
and Windows on x86-64 and on Arm (Windows 11). Binary installation requires no separately installed compiler, Dolt
server or MSVC redistributable. Run it as `kuru` (`kuru.exe` on Windows).
ChatGPT sign-in and OpenAI model requests are native to Kuru; no Codex CLI,
Node or npm installation is needed for them.

[Get started](https://replygirl.github.io/kuru/guide/first-conversation) guides you through installation and your first
conversation. If you already have Kuru, [sign in](#sign-in-after-installation)
or [update your installation](#updating).

## Install with mise

With [mise](https://mise.jdx.dev/getting-started.html) installed and activated:

```sh
mise use -g github:replygirl/kuru
kuru --version
```

`mise use -g` installs the release and selects it in your global configuration.
Omit `-g` to select it for the current project.

To install and activate an exact version, replace `VERSION` in the examples below
with a full `major.minor.patch` version from
[releases](https://github.com/replygirl/kuru/releases) that includes your platform's
archive:

```sh
mise use -g github:replygirl/kuru@VERSION
```

`mise install github:replygirl/kuru@VERSION` downloads that version without changing
the active selection; run it explicitly with
`mise exec github:replygirl/kuru@VERSION -- kuru`.

Mise's GitHub backend applies a default release-age cooldown to latest-version
resolution. A full `major.minor.patch` pin bypasses that cooldown when installing
a newly published release. See [available releases](https://github.com/replygirl/kuru/releases).

## Install with Homebrew

On Apple Silicon macOS or Linux on ARM64/x86-64:

```sh
brew install replygirl/kuru/kuru
kuru --version
```

The dedicated tap is [replygirl/homebrew-kuru](https://github.com/replygirl/homebrew-kuru).
It installs the same native release executable, embedded Dolt engine, licenses,
manual and shell completions. It requires no Rust compiler or separately installed
Dolt. Intel macOS is not supported. Homebrew manages upgrades:

```sh
brew update
brew upgrade kuru
```

`kuru update` refuses Homebrew-owned executables before downloading or staging
anything. Use Homebrew's upgrade command to retain its installation ownership.

## Installing a release packaged for npm

Install `@replygirl/kuru` with optional dependencies enabled. npm downloads
the launcher and just one native archive for your platform. On Unix, use a
supported Node.js release with `process.execve`, such as Node.js 24 or 26.

To check availability, run `npm view @replygirl/kuru@latest version bin`.
A CLI release lists `kuru` under `bin`. If you see only a registration version,
use one of the other installation methods below.

```sh
npm install -g @replygirl/kuru@latest
kuru --version
```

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

```sh
curl -fsSL https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.sh | bash
```

The default destination is `~/.local/bin`. Add it to your shell's `PATH` and
check the version. Keep that directory on your `PATH` for future terminals.

```sh
export PATH="$HOME/.local/bin:$PATH"
kuru --version
```

The bootstrap requires Bash 3.2 or newer, curl, tar, gzip, and either `sha256sum`
or `shasum`, alongside standard macOS/Linux command-line utilities. It resolves
latest once, then verifies the selected version's immutable executable archive
and, for a marked release, its matching shell-support archive using SHA-256.
The five support files are checked and placed under the selected install directory
before the executable is replaced. The stable Unix manual page is published
only after the executable replacement is confirmed. The bootstrap does not run
the downloaded executable during installation or edit shell profiles.

The Unix bootstrap allows 15 seconds to connect. curl stops a download
if the transfer stays below one byte per second for 60 seconds. Large
downloads can continue as long as data keeps arriving at that rate.

To choose a version and destination, download the script and pass options:

```sh
curl -fsSL https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.sh -o /tmp/kuru-install.sh
bash /tmp/kuru-install.sh --version VERSION --install-dir "$HOME/.local/bin"
```

`KURU_INSTALL_DIR` also sets the destination; `--install-dir` takes precedence.
Use `--help` for all options. An existing symlink or directory at the `kuru`
destination is rejected. Before replacement, failed downloads, validation errors
and handled interruptions preserve the previous executable and remove staging files.

## Install with PowerShell

In stock Windows PowerShell 5.1:

```powershell
irm https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.ps1 | iex
```

The default destination is `$env:LOCALAPPDATA\Programs\kuru\bin`. Add that directory to
your user `PATH` and open a new terminal. Check `kuru --version` and
[sign in](#sign-in-after-installation). The script
uses stock Windows PowerShell and .NET Framework. It loads PowerShell's own
Management and Utility modules directly from `$PSHOME` instead of searching
every installed module on first use. Its small native API bridge checks file
identities, private staging and durable publication; no separate compiler
installation is needed.

The script selects the Windows target from the machine the operating system
reports, never from `PROCESSOR_ARCHITECTURE` or `PROCESSOR_ARCHITEW6432`, so it
installs `x86_64-pc-windows-msvc` on x64 Windows and `aarch64-pc-windows-msvc`
on Windows 11 on Arm. Run it from 64-bit stock Windows PowerShell 5.1. An explicit
`-Target` must equal that native target: requesting the x64 build on Arm, or
the Arm build on x64, fails with `Requested target ... does not match the
native machine target ...` before anything is downloaded. The downloaded
`kuru.exe` must carry the native PE machine. A release that has no archive for
the native target fails with `Release vVERSION publishes no TARGET archive;
nothing was installed.`; releases before Windows on Arm support publish only
the x64 ZIP.

To choose an exact version or use a local release directory:

```powershell
irm https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.ps1 -OutFile "$env:TEMP\kuru-install.ps1"
& "$env:TEMP\kuru-install.ps1" -Version VERSION -ReleaseBase C:\Downloads\kuru-release -InstallDir "$env:LOCALAPPDATA\Programs\kuru\bin"
```

Replace `VERSION` with the release stored in that directory. Choose an ordinary
directory on a local drive for installation. `-InstallDir`
and `-ReleaseBase` override `KURU_INSTALL_DIR` and
`KURU_RELEASE_BASE`. A custom release directory requires `-Version`. The script
freezes latest to an explicit version, verifies the ZIP checksum and its exact
three regular members. A marked release also requires a checksum-verified
target-paired shell-support ZIP with exactly five files, installed under the
selected install directory before `kuru.exe` is replaced. It never runs the
downloaded candidate to validate it or edits shell profiles. Reparse points,
extra hardlinks, unsafe names and unexpected installation objects are refused.

The Windows bootstrap allows 15 seconds to get a response and 15 seconds
for each read. It checks archive sizes and structure throughout extraction.
If an earlier update needs trusted recovery, the installer waits for that
helper to exit before proceeding.

Add `-Verbose` when running the saved PowerShell script to see bootstrap stages
while troubleshooting installation. If Windows refuses to move the executable,
the error includes the `MoveFileExW` code, the system message and the outcome
the installer could verify. If that outcome is uncertain, inspect the retained
installation and stage before trying again.

## Sign in after installation

Open a terminal in your project directory. With the default `codex` provider,
sign in with your ChatGPT subscription and start Kuru.

```sh
kuru login
kuru
```

[Ask a question and inspect the reply](https://replygirl.github.io/kuru/guide/first-conversation#start-a-conversation).
For a credential-free interface check, use `kuru --provider demo` after
installation. Its replies are fixed.

Use `kuru login --no-browser` to open the printed URL yourself, or
`kuru login --device` for device authorization. Kuru manages its own
[sign-in credentials](configuration.md#authentication).
`kuru auth` reports redacted local status. `kuru logout` requests revocation
of Kuru's ChatGPT grant and signs out locally.

For API-key access, supply `OPENAI_API_KEY` through your environment or secret
manager. Run `kuru --provider responses models`, then replace `MODEL_ID` in
`kuru --provider responses --model MODEL_ID` with an exact chat model ID. See [authentication configuration](configuration.md#authentication)
for storage overrides and migration from the removed `codex_command` setting.

Kuru opens in the current directory, or in the directory selected with `-C`.
Built-in file tools and automatic configuration and prompt discovery exclude
Kuru's private data directory. See
[storage and authority](configuration.md#storage-and-authority).

## Supported platforms

| System | Architecture | Target |
| --- | --- | --- |
| macOS | Apple Silicon | `aarch64-apple-darwin` |
| Linux | ARM64 | `aarch64-unknown-linux-gnu` |
| Linux | x86-64 | `x86_64-unknown-linux-gnu` |
| Windows 10 version 1809 or newer | x86-64 | `x86_64-pc-windows-msvc` |
| Windows 11 or newer | ARM64 | `aarch64-pc-windows-msvc` |

Linux archives are built on Ubuntu 24.04 and require a compatible glibc. The
supported Linux targets use GNU libc, including source builds with the bundled
engine. The shell bootstrap detects its macOS/Linux host; `--target` selects
another supported tar target. PowerShell uses the ZIP for the native Windows
machine and accepts only that target as an explicit `-Target`. Windows on Arm
requires Windows 11 because the installer's stock .NET Framework 4.8.1 runs
natively on Arm64 only there; x64 keeps the Windows 10 version 1809 floor.
Windows 10 on Arm is not supported.

Intel Macs (`x86_64-apple-darwin`) are not supported after v0.9.0, and the
current shell bootstrap refuses them before downloading anything. On Apple
Silicon, a Rosetta-translated shell reports `x86_64`; the bootstrap detects the
translation and selects `aarch64-apple-darwin` instead. To install
v0.9.0 on an Intel Mac, use that tag's own bootstrap with an explicit version:

```sh
curl -fsSL https://raw.githubusercontent.com/replygirl/kuru/v0.9.0/packages/kuru-delivery/support/install.sh | bash -s -- --version 0.9.0
```

## Release archives

Release archives use `kuru-VERSION-TARGET.tar.gz` for macOS/Linux and
`kuru-VERSION-TARGET.zip` for both Windows targets (`x86_64-pc-windows-msvc`
and `aarch64-pc-windows-msvc`), alongside `SHA256SUMS`.
Each archive includes the executable,
`LICENSE` and `README.md`. New marked releases also have a matching
`kuru-VERSION-TARGET-shell-support.tar.gz` or `.zip` containing Bash, Zsh,
Fish and PowerShell completions plus `man/kuru.1`. For offline installation,
place that sidecar beside the core archive and `SHA256SUMS`; older unmarked
releases need only the core archive. To install from
an HTTPS mirror, pass its literal version directory and an explicit version:

```sh
bash /tmp/kuru-install.sh --version VERSION \
  --release-base https://github.com/replygirl/kuru/releases/download/vVERSION
```

For offline installation, download the matching archive, its sidecar when
present, and `SHA256SUMS` into
one directory and use that directory as `--release-base`:

```sh
bash /tmp/kuru-install.sh --version VERSION --release-base /path/to/release-files
```

`KURU_RELEASE_BASE` sets the same option; the CLI takes precedence. Custom bases
require `--version` and are used directly, without appending another version
directory. Remote sources and redirects must use HTTPS. Downloads and extraction
run under a per-step file-size limit (a lower inherited `ulimit -f` hard limit
still applies), and checksums are verified before extraction. Checksums detect
corruption; trust comes from the release source you choose. Each step's limit
also covers its error output, so send the installer's output to a terminal, a
pipe or a new file rather than appending it to a log already over 64 KiB.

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

## Shell completions and manual page

The current direct installer places verified support snapshots at
`INSTALL_DIR/share/kuru/VERSION/TARGET/`. Unix installs also maintain the regular
file `INSTALL_DIR/share/man/man1/kuru.1`.

Kuru uses the Usage completion engine and derives its completion scripts and
manual from the same Clap command tree that parses commands. The default scripts
ask the installed Kuru executable for candidates; no separate Usage installation
is required. This completion request runs before project configuration, trust,
memory or provider startup. Put the selected install directory first in `PATH`
before loading a script, including when you chose a custom `--install-dir` or
`-InstallDir`, so the script's `kuru` command resolves to that same executable.
For example, on Unix use `export PATH="INSTALL_DIR:$PATH"`; in PowerShell use
`$env:PATH = "INSTALL_DIR;$env:PATH"` for the current session.

For the default Unix install, load completions from the fixed installed
executable in your chosen shell:

```bash
eval "$("$HOME/.local/bin/kuru" completions bash)"
```

```zsh
eval "$("$HOME/.local/bin/kuru" completions zsh)"
```

```fish
"$HOME/.local/bin/kuru" completions fish | source
```

On Windows, load PowerShell completions from the installed executable:

```powershell
& "$env:LOCALAPPDATA\Programs\kuru\bin\kuru.exe" completions powershell | Out-String | Invoke-Expression
```

If you have installed the Usage executable and prefer it to answer completion
requests, add `--external-usage` when generating a script, for example
`kuru completions bash --external-usage`. The four default scripts remain
self-contained; the external option changes the generated script's helper and
uses Usage's generic completion script. Its Bash variant also requires the
`bash-completion` shell package to be loaded. The default Bash script uses the
installed Kuru executable and needs no such package. Its generic Bash variant
caches the embedded command spec as a file under
`${XDG_CACHE_HOME:-~/.cache}/usage/`, pruning cache entries for this version
family older than 30 days. That cache write is the default script's only
disk access beyond the completion request itself; the external mode's
separately installed `usage` executable does its own reads (its own config,
cache and completion logic) that Kuru neither controls nor observes.

A path-valued option or argument (an install directory, a config file, and
similar) completes by listing entries in your current working directory —
read-only, and only the directory you are already in — rather than any
project or Kuru-managed path.

**Known limitation**: a path candidate with a space in its name does not
complete correctly in the default Bash script. `compopt -o filenames` — which
tells Bash to quote a completion as a filename — is never invoked for Kuru's
own path-valued options, on any Bash version: the pinned completion engine
answers a typed path argument by listing the directory itself and returning
each entry as a plain candidate string, the same protocol path used for an
ordinary non-path value, rather than telling the script to switch into
file-completion mode. Confirmed directly on the system `/bin/bash` 3.2
shipped on unpatched macOS, sourcing the generated script by hand:
`COMPREPLY=([0]="my dir/" [1]="plaindir/")` for a directory named `my dir`
next to an ordinary one — Bash then inserts the unescaped text verbatim,
splitting the completed line at the space. The generated script's logic here
does not vary by Bash version, so the same result is expected (not
independently run here) on Bash 4+. Not fixable in Kuru's own code without
reimplementing the pinned engine's argument-position-aware candidate
classification; tracked as a limitation of the pinned dependency rather than
patched locally.

For ordinary Unix `man kuru`, include the selected install root's manual
directory in `MANPATH`, for example
`MANPATH="$HOME/.local/bin/share/man:${MANPATH:-}" man kuru`. `kuru man` emits
the manual directly. The installer does not edit your profile. If you choose to
save an activation line yourself, keep this fixed executable path rather than
a versioned support-file path. After a settled update, start a new shell or
reload the line to get the new command tree; an already-running shell retains
the completion code it previously loaded. A failed or uncertain update does
not promise synchronized activation: finish the normal update recovery first.
Older updaters can install the compatible core executable without adding its
new sidecar; rerun the current verified installer for that exact version and
install directory to repair managed support, or use the installed executable's
pure `completions` and `man` outputs for files you manage yourself.

From a checkout, `bash scripts/install.sh` forwards these binary-install options
to the shell bootstrap; `& .\scripts\install.ps1` forwards PowerShell options to
the Windows bootstrap.

Run `kuru voice check` to speak and recognize a fixed phrase in memory
without a microphone, a speaker or an account. `kuru voice licenses` prints the speech engine and
model notices. The English speech model is included in the executable.

The executable includes its verified full-Dolt engine and upstream licenses.
First memory use extracts them locally, so an offline installation also supports
a first offline demo conversation. Ordinary commands start or attach to a
private per-project memory service from that same executable; no database daemon
or operating-system service is installed. It exits once clients and accepted work have drained. See [memory storage](memory.md).

## Build from source

Building requires mise 2027.1.1 or newer, a C compiler for the legacy SQLite
importer, and standard platform build tools.

```sh
git clone https://github.com/replygirl/kuru.git
cd kuru
bash scripts/install.sh --source
```

On Windows, install the Visual Studio C++ Build Tools and Windows SDK, then use
the native PowerShell entrypoint from the checkout:

```powershell
& .\scripts\install.ps1 -Source
```

The owning mise task builds the explicit MSVC target with a static CRT. To set
the destination, pass `-InstallDir` or set `KURU_INSTALL_DIR`; release-selection
options are not source-build options. Like the bootstrap it forwards to, the
checkout entrypoint loads PowerShell's own Management and Utility modules
directly from `$PSHOME` before its first command instead of searching every
installed module on first use.

The source installer prepares the pinned Rust toolchain and verified engine
archive through package-owned mise tasks. It installs into `~/.local/bin` on
macOS/Linux or `$env:LOCALAPPDATA\Programs\kuru\bin` on Windows.
It builds for the current host and rejects a foreign `CARGO_BUILD_TARGET` before
installing an executable; use the build task for cross-compilation.
For another binary directory:

```sh
KURU_INSTALL_DIR="$HOME/.local/bin" bash scripts/install.sh --source
```

The source installer builds the locked release profile and atomically replaces
the executable. It refuses a symlink or directory at the destination and uses
your selected checkout revision. Maintainers with the repository toolchain can
run `mise run install`; see [development](development.md) for setup and platform
requirements. Source installation does not require the full maintainer toolchain;
it omits mise's repository-setup postinstall hook while preparing Rust and
builds without the maintainer build cache. It does not alter Git commit or push
hooks.

For direct Cargo builds or offline source preparation, see the
[bundled engine build inputs](development.md#bundled-engine-build-inputs) guide.

## Updating

For a mise-managed binary selected as latest:

```sh
mise upgrade github:replygirl/kuru
```

For an exact pin, select the new version with `mise use -g
github:replygirl/kuru@VERSION`. Use mise to update its managed binaries.

On Unix and Windows, npm installations use
`npm install -g @replygirl/kuru@latest` to upgrade a global command.
For a project dependency, select the new version in that project.
`kuru update` recognizes the native package behind the launcher and refuses
both source and release updates before any build, download or replacement.
Update notices include the npm command.

On Unix, `kuru update` refuses mise- and Homebrew-owned installations in both
release and source modes before downloads or builds. Ownership is determined
from the resolved installation path, including aliases. Use the owning manager:
`mise upgrade github:replygirl/kuru` or `brew upgrade kuru`. See
[Install with Homebrew](#install-with-homebrew) for the tap.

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

Replace `VERSION` in both places with the desired release. This command also
works in PowerShell. The updater requires an
explicit version and release directory, which can also be a local directory.
It validates the archive in Rust and defaults to replacing the running executable.
It keeps the running executable's target, so an x64 `kuru.exe` running under
emulation on Windows on Arm keeps updating to x64 builds.
It requires no compiler or interpreter. Kuru does not install background updates.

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

On Windows, the current trusted executable performs replacement through a
verified helper copy. Before moving the installed executable, the helper
reserves rename access to that file. If a reader blocks renaming, the helper
waits up to two seconds for access. If the reader still blocks the move,
the update fails with the original executable in place. Close applications
holding that file before trying again.

The helper records publication before reporting success and waits
for the old process to exit before cleanup. The parent waits through slow verified
copies as long as the helper advances. Two minutes without a completed step
or image transfer triggers a stall report. Connection startup and incomplete
messages have shorter limits. Only the final acknowledgment and verification
of the installed file establish that replacement succeeded.
During both post-exit cleanup and PowerShell installer recovery, Windows may
accept deletion of the old executable but keep it open temporarily. If Windows
denies access while the helper checks for removal, the helper waits up to two
seconds for the name to disappear. It never repeats the deletion during this
wait. If Windows refuses deletion or the helper cannot confirm removal, Kuru
keeps the backup and recovery receipt. Close other old Kuru instances if
cleanup remains pending.

Rerunning the normal PowerShell installer reconciles the private receipt,
including an interrupted update where `kuru.exe` is absent.
It refuses an unknown replacement at that path. A verified helper cache entry is
retained for recovery and occupies approximately one executable per updated
current-version digest, under `$XDG_CACHE_HOME\kuru\update-helpers` when that
variable is set, otherwise `%LOCALAPPDATA%\kuru\update-helpers`.

An older release installed over a Windows development build larger than
128 MiB may reject the previous helper on its next update. Close old Kuru
processes and run the current PowerShell installer with `-Recover` and the
same `-InstallDir`. It verifies the installed image and clears the completed
receipt for the oversized helper. Then retry the update.

For a source installation, select the desired revision and install it again, or
run `kuru update --source /path/to/kuru`.

Each native source command can run while it produces output. A 30-minute
gap with no output or pipe closure stalls the build before publication.
Kuru continues to drain both streams after its Unix diagnostic preview fills.
Background update notices also limit read inactivity, so a manifest can arrive
over several successive reads.

The native Unix source updater invokes the selected checkout's package-owned mise
build directly and copies its verified output without executing it. Read-only
Cargo hardlinks remain build inputs. Ctrl-C waits for the same owned build and its
children, or an already-started installation transaction, to settle before exit.
The source first-install script retains its existing installed `--version` smoke
check after publication.

## Releasing

Maintainers dispatch the Release workflow from main. It calculates the next
version from conventional commits, runs the gate, creates or recovers the signed
version commit, builds every supported native target and generates Communiqué
notes. It verifies the staged release on each platform and deploys the docs
before public release. See [release operations](release.md) for credentials
and recovery.

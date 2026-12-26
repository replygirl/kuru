# Design

## Context

The candidate verifier already checks each target's final core executable archive and its shell support. A single npm identity allows the maintainer to configure one publisher. PowerShell and POSIX launch mechanics differ even when command arguments match.

## Goals / Non-Goals

Generate deterministic local tarballs with package-owned Rust tooling and one small launcher. Keep registry publishing and live candidate acceptance separate. Avoid a second updater, a JavaScript SDK and any package lifecycle scripts.

## Decisions

- Use the existing native target catalog. Represent each OS and CPU as an exact prerelease version of the same package. The stable package selects [npm aliases](https://docs.npmjs.com/cli/v12/using-npm/package-spec/#aliases) through optional dependencies. A single universal binary package would fetch every platform.
- Start from verified archive bytes. Generate deterministic package manifests, license and payload inventories directly from Rust. Avoid npm pack defaults, environment-specific file selection and an extra release binary build.
- On Unix use [process.execve](https://nodejs.org/api/process.html#processexecvefile-args-env) to transfer the foreground process and its streams. Windows starts the native executable directly with inherited streams and observes its result. A shell intermediary would reinterpret metacharacters and complicate signals.
- Recognize the canonical executable within its package using the private carrier directory and adjacent manifest. A hardcoded install prefix would miss local, alternate-prefix and symlinked installations. No package metadata becomes replacement authority.

## Risks / Trade-offs

- [Optional dependency omitted] → Give explicit reinstallation and platform guidance. Never fetch at launch.
- [Alias resolution or precedence] → Check scoped aliases, exact versions, platform selection and stable precedence with an isolated registry. Verify tar contents and a second package manager independently.
- [Personal configuration] → Isolate fixture user, cache and registry settings. Test the native update refusal on both source and release paths with observable absence of effects.

## Operational surface

The local release helper reads the assembled candidate and writes to a fresh output directory. Registry fixtures use loopback only and fake inputs. The launcher requires a supported Node version. Local generation and launcher operation require no registry tokens. The nullable optional payload path must always be checked before launch.

## Integration contract

The wrapper version is a stable workspace version. The optional dependency key combines npm OS and CPU, and each value names an exact scoped alias to that version with a platform suffix. Carrier manifests pin a target, executable name, CPU and OS. Only a verified matching payload is executed. Unix and Windows share the checked npm identity and update hint. Existing non-manager behavior remains unchanged.

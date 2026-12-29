# Design

## Context

The 0.13.0 launcher pins five aliases to different prereleases of itself.
The pinned npm client retains all five aliases in a clean lockfile. Separate
names make the installed and published identities identical, remove dependence
on alias handling and let the registry describe each platform independently.

## Goals / Non-Goals

Keep the same command, supported platforms, platform filters and signed binary
sources. Do not change the release dispatch, publish a new CLI from a local
machine, or alter earlier packages and tags.

## Decisions

- Use the existing installation names and exact launcher version. Derive
  names from the delivery target catalog. Check the installed name, version,
  platform, target and executable before launch. Keep the old carrier layout
  recognizable to update policy alongside the new names.
- Test one lock with fresh prefixes and caches across the platform matrix.
  Check actual archive requests and installed paths. Keep real host execution
  separate from npm's OS and CPU selection overrides.
- Read each registry document by its expected name. Validate the complete
  set before any write and on confirmation. Track success by package name,
  since the six versions are now identical. Keep bounded read retries, a
  single write per missing package per attempt and the launcher last.

## Risks / Trade-offs

- Each public name needs independent registration and trust. Use a script-free
  registration prerelease with no binary under a separate registration tag.
  Check live configuration independently of loopback tests.
- Existing locks keep their old graph. Document how to upgrade and verify a
  fresh lock without copying an installed tree between systems.
- One registry document can lag another. A stale view cannot establish success
  for the full set. Reject mismatched bytes, broken current tags and downgrades.

## Operational surface

Keep the GitHub-hosted Release job on main with the npm environment and
package-specific OIDC. No new secrets, server or deployment entrypoint.
Use delivery's pinned Node and npm on the existing CI runner. Preserve Apple
silicon macOS, glibc Linux and Windows on x64 and Arm64. The release workflow
remains responsible for the first stable version of each platform package.

## Integration contract

Each public name has its own versions and tags. The launcher exposes
`kuru.cjs` and exact `optionalDependencies`. The five native manifests use
npm OS and CPU names, Linux glibc where applicable and the existing Kuru
target and byte count. Local registries serve distinct documents and
tarball paths. Publisher tests scope simulated OIDC exchanges to the package
being written and use only synthetic credentials.

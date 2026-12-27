# Design

## Context

A package contains every contribution inline in a checked UTF-8 manifest. The approved digest already covers these bytes. The connector and archive packages now provide bounded acquisition and in-memory reading.

## Goals / Non-Goals

**Goals:** Select exactly one reviewed package, preserve the content digest across transports and require an explicit update for every new source or revision.

**Non-Goals:** No package registry, signing service, code extraction, dependency resolver, credential source, source checkout or private repository support.

## Decisions

- A root has either `kuru-package.toml` or `kuru-collection.toml`. The index has a format and an ordered bounded list of unique package names. The name itself determines the sole child directory. A lone member is unambiguous. Otherwise the CLI shows choices for `--select`.
- Inspect every tar entry before selecting a document. Permit a single enclosing directory shared by all files. Reject competing declarations at the selected root and match any pinned revision against the global archive comment. The commit identifies the requested download and the digest binds its selected manifest.
- Canonical local sources use checked directories, limited reads with file revalidation and private state exclusion. Bound remote input to 8 MiB and inflated tar data to 32 MiB. Never unpack an archive into a filesystem.
- Run the connector only on explicit install or update before acquiring a publication lock. Preserve the saved outer location and derive the member of a subsequent update from the installed name. Do not print secrets from rejected sources.

## Integration contract

The package connector validates public HTTPS addresses and fixed GitHub coordinates, checks resolved addresses, bounds read waits and bytes and accepts only a complete success response. The application never sends credentials and never invokes Git. Synthetic archive fixtures cover repository layout and pin mismatch independently of the connector transport fixtures.

## Risks / Trade-offs

Source exporters may omit the revision comment. In that case a pinned install refuses the response. Direct archive installs still require the exact approved digest. Loose files in an archive are inert and contribute no authority. Never infer a package's identity from a wrapper directory or the hosting site.

## Operational surface

The person invokes the installed native Kuru binary on the local machine. There is no listener, separate runner, secret, container or additional executable. One explicit install or update may request one public HTTPS archive under the connector limits. The same application handles supported host architectures. Local installs, ordinary launches, package inspection, disable and removal require no network.

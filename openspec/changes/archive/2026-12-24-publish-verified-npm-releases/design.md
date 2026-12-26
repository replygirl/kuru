# Design

## Context

The selected signed commit can differ from the dispatched commit. The verified archive directory and release checks already exist under read-only authority. npm versions are immutable, and public registry metadata cannot prove a trusted publisher has permission to write.

## Goals / Non-Goals

Keep release packaging inside delivery. Use the pinned package-local Node and npm clients. No independent publish entrypoint, user token fallback, package registration, hosted fixture, installation dependency or automatic rollbacks.

## Decisions

- Perform public checks during planning. Minting an npm identity there would expose it to a job that prepares repository changes. Require the specific workflow and dedicated environment in the owner's trusted publisher settings.
- Record tarball integrity from the selected complete candidate during assembly. Publish an immutable artifact and verify the same inventory and selected version before any registry effect. A fresh build in the privileged job would extend authority to the build and permit byte drift.
- Compare all relevant published versions before the first mutation. Publish carriers under fixed platform tags and the launcher last. Running each publish blindly would make a partial failure permanently unrecoverable.
- Use an isolated working directory, explicit public registry, ignored scripts and a clean client environment. Run the fixture against a disposable loopback registry without a publishing identity.

## Risks / Trade-offs

- [Approval not configured] → Document what public preflight cannot prove. Permit recovery on the original run after setup is corrected.
- [Older release retried] → Use semantic version precedence and disallow downgrade or replacement.
- [Lost publication reply] → Require matching registry integrity. A missing or ambiguous read cannot prove success.
- [Untrusted package contents] → Bind inputs to the unprivileged assembly and never execute them as a publisher.

## Operational surface

The existing hosted Linux Release workflow remains the only publication mechanism. The npm owner configures one trusted publisher bound to the repository, workflow and dedicated environment. Build jobs receive no npm identity. Local tests use only isolated data.

## Integration contract

Use npm's public scoped package metadata for preflight and exact integrity checks. Use the pinned client with OIDC during authorized Release runs. GitHub publication and the previous-release update checks retain their existing order. An npm failure never replaces a GitHub asset or changes an already published version.

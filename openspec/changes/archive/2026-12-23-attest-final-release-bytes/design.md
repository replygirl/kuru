# Design

## Context

A dispatched Release run selects a version commit after startup. GitHub's standard provenance takes its source identity from the run's OIDC claims. That identifies the workflow revision but cannot alone identify this second checkout. Candidate archives may also be reused after platform signing. The Windows ARM64 engine input can come from a different compile run.

## Goals / Non-Goals

Make the binding checkable against the final candidate before acceptance. Keep publisher identity checks, platform signing, packaging and immutable publication intact. No new trust root, installer check, custom signing key or online check at launch is introduced.

## Decisions

- Keep standard GitHub provenance for ecosystem clients. Sign a second versioned Kuru predicate over the same subjects, recording the version, dispatch, compiled checkout and full engine inventory. Replacing the standard predicate would interfere with clients that require SLSA provenance.
- Prepare evidence from the checked version checkout, including the exact committed engine manifest. Inspect the executable produced by the existing final archive decoder. Look for the pinned compressed archive with its required header, length and trailer. Bound both the scan and collision rehash work and require exactly one full digest match. This avoids downloading the engines again or measuring an unsigned build. The embedded executable digest is explicitly the pin enforced by native provisioning.
- Retain an origin receipt with the pin-verified Windows ARM64 input. Record the actual checkout, run and attempt only on compilation and reject or rebuild a cache entry without matching evidence. The receipt identifies a Kuru build of the exact bytes, even when an earlier signed package is reused. Never infer the compiler from the consumer run.
- Put evidence beside the candidate outside dist. Let the pinned signer hash each published file itself. A read-only verifier checks both bundles with GitHub CLI, the full subject set and the expected typed predicates. No user-supplied verification transcript is accepted. This catches a different workflow or source even if an archive digest agrees.

## Risks / Trade-offs

- [Transient signing or verification failure] Keep the candidate immutable. Reruns reuse the selected artifacts and verify new evidence before any promotion.
- [Cache evidence] The compiler receipt is produced by the build workflow under the existing main-only cache policy. It is a recorded observation by Kuru, separate from upstream authentication. Digest, size and recipe checks remain required.
- [Hosted evidence] Fixtures cannot establish a SLSA level or live mise installation. Require verification against an authorized release before making either claim.
- [Future format] A new compressed format, unknown engine inventory or ambiguous match fails closed until its checks are added.

## Interaction contract

The delivery maintenance CLI emits a bounded candidate predicate for the signer or verifies the supplied bundles against an explicit local candidate. Errors are fatal and never reveal authentication material. Normal Kuru commands do not invoke this machinery.

## Operational surface

Release orders final assembly, signature creation, signature verification, native staging and publication. Only the signing job gets attestation write permission. It has no source checkout or compiler. Existing Windows signing and Pages identity grants retain their separate duties. Use GitHub-hosted Ubuntu runners with the pinned signer and bundled GitHub CLI. Signing uses the job token and OIDC. No new stored secret, listener or container is needed. Build and installer jobs gain no signing privileges. Keep each producing attempt's artifact identity on partial reruns.

## Integration contract

Pin [actions/attest](https://github.com/actions/attest/releases/tag/v4.2.2) to its full commit. Use [GitHub CLI verification](https://cli.github.com/manual/gh_attestation_verify) with the repository, Release path, main, exact dispatch SHA, hosted runner and predicate type. Check the standard [SLSA provenance](https://slsa.dev/spec/v1.2/build-requirements) and Kuru-specific predicate against the exact selected source and all published subjects. The committed inventory remains the authority for target, archive and executable identities.

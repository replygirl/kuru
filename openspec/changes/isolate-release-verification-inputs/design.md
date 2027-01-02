# Design

## Context

Predecessor selection constructs the public client immediately before reading the listing. Windows verification creates both its client and its isolated native mise installation in the middle of validation. Existing tests check the individual parsers and native isolation. The transition from an authenticated archive to the accepted cold session also needs a repeatable offline check.

## Goals / Non-Goals

Run the existing decision sequence against generated assets and a private installation tree. Preserve production command lines, host checks, fixed origins, cleanup, errors and successful evidence. Do not add CLI switches, production overrides, live release traffic or any publishing path.

## Decisions

- Split out private functions at the existing construction sites. An additional public configuration format would let a caller change the source of release evidence.
- In unit tests, route the checked requests to a local HTTP listener and supply recorded command results from a synthetic installation. Pure parser tests alone cannot detect a mixed tag, install or history across steps. The existing native and post-publication checks still exercise the real processes.
- First verify the public release contract suite. Then extract the private functions, add negative and positive scenarios and repeat the suite.

## Risks / Trade-offs

- [Risk] A fixture might become an alternate production origin. → Compile fixture data and redirection only under `cfg(test)`, with no process-wide configuration and no live tokens.
- [Risk] A fixture could mask a release policy regression. → Use normal package and checksum code, require the expected receipt, independently change inputs and check that cleanup still runs after late failures.

## Seam ownership

The public entrypoints select platform and transports. The existing delivery helpers own release metadata, package validation, temporary directory and cleanup. Each test owns its own HTTP server, fixture files and command observations.

## Integration contract

Preserve repository-specific pagination, the API-only authorization header, tag commit and immutable asset digests, shell support and PE checks, isolated mise settings, demo session continuity, extracted engine evidence and the no-replace receipt. Keep Windows native installation separate from synthetic verification.

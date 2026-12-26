# Tasks

## 1. Media correctness

- [x] 1.1 Reproduce damaged or shortened output and streaming EOF with deterministic byte fixtures and verify their original failures.
- [x] 1.2 Check Ogg and MP3 physical continuity, remove reliance on estimated duration and verify complete and damaged sequences.
- [x] 1.3 Use a forward-only WebM source with checked boundaries and expected packet count, then verify streaming and indexed inputs.
- [x] 1.4 Keep MP4 seeking specific to that reader and verify real AAC decoding with a trailing index fixture.

## 2. Caller contract

- [x] 2.1 Describe the conversion and caller responsibilities, then check the full decoder group, connector lint, type checking, tooling and documentation.

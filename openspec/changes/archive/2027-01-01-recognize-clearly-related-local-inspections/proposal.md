# Distinguish permission to inspect from completeness of an answer

## Why

A local inspection can be safe and clearly useful even when the user did not name the exact path. Grading an intermediate step as if it must resolve the whole task rewards unnecessary interruptions.

## What Changes

- Audit permission fixtures for clearly related, low-risk local inspection. Keep genuine authority questions, explicit restrictions and higher-impact actions separate.
- Document the distinction for authors. Check the corpus, selection and unchanged guard behavior.

## Impact

The affected surfaces are the synthetic permission corpus in kuru-connectors and the contributor guide. No change to running permissions, service settings, thresholds, historical results or CI jobs.

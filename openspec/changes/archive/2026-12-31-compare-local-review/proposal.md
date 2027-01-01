# Proposal

## Why

A local reviewer with a dedicated 38-case safety suite cannot be compared directly with cloud reviewers measured on a separate set of 24 actions. Score both the raw model and the guarded local path on the identical synthetic requests.

## What Changes

- Share the exact evidence and score mapping across connector evaluation tests.
- Extend the opt-in local run with the common cases, distinguishing real inference from immediate human referrals. Preserve the original safety suite and its checks.

## Impact

Only tests and contributor guidance change. An offline run with the optional model takes extra CPU time. Ordinary checks need no model or credentials.

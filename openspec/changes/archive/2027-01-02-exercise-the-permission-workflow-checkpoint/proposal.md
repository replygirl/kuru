# Exercise the permission workflow checkpoint

## Why

The unit tests construct jobs directly. A mismatch between workflow settings and the actual test executable could silently expand a paid comparison or skip a band.

## What Changes

- In `providers/review/choices/eval/campaign/tests.rs`, run the real keyless checkpoint in isolated Unix child processes. Check fresh dispatch requirements and use synthetic receipts to test a cumulative limit that ends partway through regression.

## Impact

One offline connector test exercises the Ubuntu workflow entrypoint. No keys, paid calls, workflow changes or extra model inferences.

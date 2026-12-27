# Proposal

## Why

In Windows job 160920250925 the activation recovery test exhausted 51 retries after releasing its held license. The holder was unknown, but running an executable from inside the candidate introduces a second possible holder that the fixture cannot release.

## What Changes

- In `packages/kuru-memory/src/provision/native_tests.rs`, use the existing extracted ZIP for the Windows recovery success case. Keep the native lock, license handle, checked refusal, release timing, directory identity and payload checks.

## Impact

The test avoids one redundant engine launch. Production, retry limits, the persistent hold case and the independent bundled probe tests stay unchanged.

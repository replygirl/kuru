# Proposal

## Why

The [Windows x64 package check](https://github.com/replygirl/kuru/actions/runs/52172688089/job/161331462111) passed every test but covered 10,240 of 10,798 lines, below 95%. The successful launch tests leave important refusal paths untested.

## What Changes

- Add Windows platform tests for mismatched Jobs, package identities and permissions using retained test processes.
- Check that missing or ambiguous launch evidence never proves a clean startup or a completed storage cleanup.
- Exercise the native control fixture when a descendant exits before its readiness signal.

## Impact

Only Windows platform tests and their private fixtures change. Exercise both supported Windows architectures. Keep the existing line gate and all production checks intact.

# Compare the same review instructions across transports

## Why

The permission evaluation needs a fair way to test wording changes before shipping them. Separate policies for each transport would train the experiment on the choice of provider.

## What Changes

- Exercise a shared policy input in the existing request builders with the current instructions as a wire control. Keep challengers and local comparisons in the connector test binary.
- Add paired scoring by family, automatic elimination and offline tests of safety and utility regressions. Restrict automatic prompt search to the inner bands.
- Retain the existing historical comparisons. Document how to run the local check with a verified optional model.

## Impact

Connector request formatting gains a test seam. No active prompt, permission, model, threshold or deadline changes. Offline tests and an optional local measurement require no provider credentials. Paid workflow integration follows separately.

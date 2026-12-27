# Proposal

## Why

The earlier Windows process environment could not protect every name inside a writable root, and the x64 runner lacked that facility. The shell contract requires Windows to withhold both private records and local endpoints, including from descendants.

## What Changes

- Compare an unregistered token with a fresh Windows AppContainer profile. Compare retiring the profile at exit with retiring it while the root is still suspended. Determine which capabilities stock PowerShell needs for startup and logging.
- Keep the comparison results in the test record. Retain a regression for the selected mechanism with network off and on. Verify the actual process token and Job, allow only the fixed PowerShell startup to use its own package storage, remove it before releasing the test workload and give the process no project file grants. Preserve Windows' application control settings.
- Require both generations of stock PowerShell to load the standard modules and fail direct access to synthetic files, aliases, private storage, a loopback listener and a private pipe. Use the ordinary launch as a positive control.

## Impact

The existing Windows platform jobs exercise the new cases. Only local, synthetic data is used. Only an owned fresh profile can be removed. The tests grant no rights to the checkout or a user's credentials. Shipping behavior and shell permissions stay unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — native Windows process tests
- [ ] agent-behavior

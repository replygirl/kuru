# Proposal

## Why

The earlier Windows process environment could not protect every name inside a writable root, and the x64 runner lacked that facility. The shell contract requires Windows to withhold both private records and local endpoints, including from descendants.

## What Changes

- Compare the initial unregistered identity with a Windows-created AppContainer profile in the process tests. Create a unique test profile, reject collisions, observe its private storage and compare retirement at child exit with retirement before first execution. Test the event registration capability needed for normal PowerShell logging without changing host logging. Run stock Windows PowerShell in the ordinary owned Job with the explicit stdio handles.
- Compare access to controlled files, aliases, an isolated working directory, a private pipe and a loopback listener from the shell and a child. Check that the same ordinary launch can reach the controls.

## Impact

The existing Windows platform jobs exercise the new cases. Only local, synthetic data is used. The registered test deletes only its own fresh profile. The tests grant no rights to the checkout or a user's credentials. Shipping behavior and shell permissions stay unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — native Windows process tests
- [ ] agent-behavior

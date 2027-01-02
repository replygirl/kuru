# Test Windows recovery after delayed image removal

## Why

The [Windows ARM64 update test](https://github.com/replygirl/kuru/actions/runs/53219349037/job/164806497488) saw verified publication, a pending receipt and access denied on the displaced name after the helper's two-second confirmation period. The test assumed no deliberate blocker meant immediate cleanup, even though another reader can outlive the helper.

## What Changes

- In windows_update.rs, release the fixture's exited process handle after Job cleanup and run a real third case with a delete-sharing reader across helper exit.
- Verify the exact pending transaction, rollback and installed identities, and require observed disappearance before recovering an accepted deletion. Continue checking the helper trace, actual PowerShell recovery, retirement of the oversized receipt, final identity and absence of candidate execution.

## Impact

Only the Windows installer integration fixture changes. An extra native handoff and a recovery add time to this test. The helper, recovery policy, production waits and release workflows are unchanged.

## 1. Protect interrupted transitions

- [x] 1.1 Add regression fixtures that trigger an existing panic through real poisoned locks and record the pre-fix outcome.
- [x] 1.2 Stop new control, tool and inbox work on uncertain state. Preserve cancellation and review cleanup. Verify explicit errors and unchanged unrelated receipts.
- [x] 1.3 Recover only valid individual progress and aborted-turn values. Verify retirement after interruption.

## 2. Carry validated runtime values

- [x] 2.1 Remove fallible selection, actor restore and mode assumptions. Account for externally fed slicing and indexing in the runtime.
- [x] 2.2 Exercise existing recovery, mode, prompt and tool acceptance. Check the runtime with the panic lints and repository gates.

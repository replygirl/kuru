# Verification

## 1. Trial lifecycle [critical]

- [x] 1.1 @regression (agent) Force a timed-out trial and early failure with a real store -> Both exits originally left a supervisor marked as unreaped before the directory could drop. The same regression now observes no awaiting supervisors after either exit and reopens the database successfully.
- [x] 1.2 @integration (agent) Run the harness suite and teardown guard -> `mise run eval:harness` passed both the failure fixture and all six real store reopen and recovery trials. The runtime suite guard for every async test also passed.
- [x] 1.3 @regression (agent) Check formatting and runtime lint -> Formatting and runtime lint passed. The trial prepares warmed options before allocating its shared backstop. The caller awaits each startup and close outside the cancellable operation.

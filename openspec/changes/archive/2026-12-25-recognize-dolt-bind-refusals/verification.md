# Verification

## 1. A refused bind of the selected port permits a new attempt [critical]

- [x] 1.1 @regression (agent) Hold the selected port with a socket that never listens and start the bundled engine -> On macOS with the previous code the engine printed `listen tcp 127.0.0.1:61818: bind: address already in use`, the form seen in Ubuntu job 160200382590, and the open failed after one attempt. With the change it opened on a second port while the socket kept the first.
- [~] 1.2 @regression (agent) Repeat 1.1 on Ubuntu and Windows -> defer: those systems run in the pull request's checks, and the pull request records the result.
- [x] 1.3 @integration (agent) Replay the captured line from a controlled child on every selected port -> Three attempts, then the failure with its private log. The unrelated exit still stops after one.

## 2. Other reports remain terminal

- [x] 2.1 @unit (agent) Compare each accepted line with changed hosts, ports, causes and surrounding text -> Only the three exact lines matched. Sixteen altered lines were refused, including a bind refused for lack of permission.
- [x] 2.2 @integration (agent) Run the package's full suite -> All 959 tests passed on macOS and 6 measurement tests stayed ignored. This includes the takeover, exhaustion, foreign-engine and cancellation tests. Clippy reported nothing for macOS or Windows x64.

# Verification

## 1. Visible, optional invitation [critical]

- [x] 1.1 @e2e (agent) Drive the built terminal across launches and inspect normal and narrow frames -> The native terminal showed the offer once across restart. Inspected 36×12, 80×24 and 120×35 frames. An incomplete frame could not confirm.
- [x] 1.2 @integration (agent) Exercise isolated private state with a changed revision and a second checkout -> The private store tests observed a fresh offer for the replacement revision and separate reviewer preferences across checkouts.

## 2. Local review lifecycle [critical]

- [x] 2.1 @e2e (agent) Use rich and plain controls for install, cancel and removal -> Native PTYs covered a declined plain prompt and a rich download, cancellation, retry and confirmed removal. Plain tests also exercised independent input buffers and incomplete choices.
- [x] 2.2 @integration (agent) Run the real optional download and embedded reviewer in a disposable project with a simulated actor -> The opt-in PTY canceled the real download, installed the verified 455843518 bytes on retry, and saw a local documentation write with no remote review. After removal and reopen the next write required human approval and a decline left the file untouched.
- [x] 2.3 @regression (agent) Exercise existing explicit, provider, Jev, rules, cancellation and history flows -> The final focused run passed 53 library, two CLI and 13 PTY cases, including the mode switch during a review and reopening in Explicit. The opt-in download was checked separately.

## 3. Delivery

- [x] 3.1 @runtime (agent) Measure an optimized application build with the reviewer reachable -> Apple silicon release build measured 158368912 bytes, 103459572 gzipped. The model remains a separate opt-in download. Seven alternating warm starts in an isolated 80×24 demo PTY reached the editable prompt in median 655 ms with the controls and 656 ms before activation. These are local observations.
- [x] 3.2 @regression (agent) Run lint, repository and documentation checks -> Host and Windows-target lint, formatting, repository checks and docs checks passed locally. Native cross-platform checks remain on CI.

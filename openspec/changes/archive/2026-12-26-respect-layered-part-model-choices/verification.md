# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Apply a higher effort override over a saved pair and a different configured model -> A new layering case failed on the lower file model before the change. Three focused core tests passed, including a saved part model with an effort-only override.
- [x] 1.2 @integration (agent) Load a managed automatic choice with a saved part preference and resolve its catalog -> All 11 runtime model cases passed, covering managed auto admission, resolution, conflicting settings, routing and exact consultation namespaces. Verified the earlier protocol record separately. The 2.8 generator observation in route-models-by-part predates the restack. Commit dd9a63d7d (#416) defines private protocol 2.12. This fix has no wire changes.
- [x] 1.3 @e2e (agent) Enter reserved part arguments and explicit literal IDs on a real terminal -> The real palette and two real part-setting PTY cases passed, including clear, escaped literals, provider scope, and a relaunch. Seven UI and palette tests, docs:check, formatting, and all-target host Clippy for core, runtime and TUI passed. Native non-host checks remain in CI.
- [x] 1.4 @regression (agent) Refuse one selected model in the runtime -> The runtime refusal case observed the scripted rejection at the start of the activity detail and in the final targeted error alongside the part, setting, source and remedy. These were fixture calls without live account access.

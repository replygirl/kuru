# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Exercise the generated command tree audit -> Jobs 160696310616 and 160701662391 reported missing help for the voice action. All three local CLI help tests now pass on the earliest public command revision, including the audit's negative controls.
- [x] 1.2 @e2e (agent) Run the native CLI at width 80 with voice --help -> Native macOS CLI output at 80 columns describes the action, lists check and licenses with their own explanations and needs no device, sign-in or connection.

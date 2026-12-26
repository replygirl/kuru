# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Run the existing HTTP dictation and changed-login fixtures against the shared sender -> The combined sender first failed both upload fixtures. Nineteen isolated connector tests then passed, including changed-login refusal, advancing and stalled uploads and Chat Completions retry behavior.
- [x] 1.2 @integration (agent) Exercise ordinary configured transports, selection and configuration edits with the existing fixtures -> Twelve provider configuration tests and eight route and trust tests passed on macOS. One opt-in run requires an explicit external local model URL and model and was skipped. No personal account was used.

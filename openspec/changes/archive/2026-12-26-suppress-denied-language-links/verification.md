# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Request hover on an authorized file while the server also returns denied links inside Markdown -> Both the Markdown case and the connected test server failed before the fix. Hover now keeps the allowed explanation and hides the denied file URI in auto-links and link destinations.
- [x] 1.2 @integration (agent) Compare Markdown, diagnostics, plain paths and normal text across syntax variants -> All nine language tool tests passed, including case variants, punctuation, embedded parentheses, ordinary text, per-file access and disconnect handling. Checked formatting and all-target host connector Clippy.

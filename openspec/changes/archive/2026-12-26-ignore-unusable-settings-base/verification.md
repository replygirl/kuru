# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Run tools with a regular file as XDG_CONFIG_HOME -> The real CLI previously returned Not a directory before resolving tools. With the configured home pointing to a file containing invalid TOML, implicit and explicit default users both list tools and the file remains unchanged.
- [x] 1.2 @e2e (agent) Use a genuine configuration directory with a malformed user selector -> Putting a regular file in the selection slot beneath an actual settings root still stops the launch with the user verification error. No settings from another user are activated.
- [x] 1.3 @integration (agent) Recheck profile, trust and variable-reference behavior -> All nine CLI reference tests and the named-user directory and redirection test passed on macOS. The two changed files were identical at the profile introduction and on the later provider branch before applying the correction.

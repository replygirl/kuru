# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Change the inventory while a package skill is selected -> The installed skill and its reference survived a change to the inventory. A new snapshot saw the change. The normal on-disk verification checks still passed.
- [x] 1.2 @e2e (agent) Inspect a package with an MCP server and exercise permission rules, hooks, and disabling -> On macOS the approved peer offered its live tool, then reported disabled and offered none. No hook or peer restarted on disable. In the headless run the allow hook could override neither ask nor deny, and the file stayed unchanged.
- [x] 1.3 @regression (agent) Add overlapping or excessive catalog entries, or lose access to personal themes -> All nine CLI package tests and both hook and server fixtures passed. They cover command shadowing, an excessive theme set, a failed personal theme directory, independent package themes and refusal of the 65th MCP server. Clippy and docs checks passed.

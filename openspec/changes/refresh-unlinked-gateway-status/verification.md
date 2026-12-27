# Verification

## 1. Concurrent report replacement [critical]

- [ ] 1.1 @regression (agent) publish over the held report before the strict Windows size check -> the original status read fails on the displaced handle and the corrected read returns only the checked successor
- [ ] 1.2 @unit (agent) inspect an actually displaced file, a linked object, a directory and invalid metadata -> only the zero-link delete-pending regular file with nonnegative size carries the new marker and strict admission remains denied
- [ ] 1.3 @regression (agent) repeat displacement, publish invalid JSON and check live and stopped receiver ownership -> at most one refresh with invalid state and ambiguous ownership rejected

## 2. Gateway commands

- [ ] 2.1 @e2e (agent) run the original disclosure and unpaired group case using the installed command fixture and loopback server -> the real command observes rejection and live service, preserves disclosure and withholds unauthorized responses

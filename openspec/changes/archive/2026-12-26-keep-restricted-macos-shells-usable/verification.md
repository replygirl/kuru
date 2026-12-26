# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Launch stock search, sort, system and TLS commands in each profile and network setting -> All four native confinement tests passed. Both access levels with network on and off started curl, openssl, uname, ls, sort and grep, preserved a normal search miss and blocked local services. This checks tool startup, not an external TLS exchange.
- [x] 1.2 @regression (agent) Stop a child and target an independent process -> The native shell could stop and reap its child. A signal probe of its parent failed in each of the four profiles. Connector stop and timeout tests also passed.
- [x] 1.3 @regression (agent) Leave a symlink and special entry in scratch -> Eight filesystem tests and ten selected connector job tests passed. The scratch fixture removed special entries and a symlink while retaining its target. Ordinary checked deletion still refused symlinks.
- [x] 1.4 @regression (agent) Use mixed-case paths and protected ancestors -> Protected names, mixed case, forbidden roots and literal paths passed in the native and connector fixtures. Clippy for both packages and the public docs and local link checks passed.

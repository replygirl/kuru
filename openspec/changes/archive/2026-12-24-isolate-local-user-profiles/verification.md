# Verification

## 1. Keep original data and launch choices [critical]

- [x] 1.1 @e2e (agent) Use an existing installation with no selector, an explicit override, a remembered choice and a return to default -> The isolated directories and session fixtures passed on macOS. The original configuration read without creating any selector. Explicit, remembered and reset selections chose the expected data and settings, including the original project history after the final reset.
- [x] 1.2 @integration (agent) Pass invalid names, malformed preferences, reserved path aliases and repository selection attempts -> The CLI refused invalid names, a 33-byte remembered choice, reserved roots in flags and environment, explicit links to another settings file and a repository profile key. A missing symlink target and a directory in place of the selected settings failed activation. Explicit recovery and profile reporting continued to work.

## 2. Keep one user's authority with that user [critical]

- [x] 2.1 @e2e (agent) Launch two terminals on one project under different users using an isolated issuer -> Two real macOS terminals used the same checkout concurrently with separate accounts at a loopback issuer. Each saw its own user and conversation profile. Changing the remembered user left the first login and session in place. Provider bodies and committed exports contained only that user’s passage. Signing out of one left the other signed in. Explicit logout succeeded even after the settings file became a directory.
- [x] 2.2 @e2e (agent) Use one workspace with different grants, trust, configuration and project choices -> The isolated CLI fixture passed on macOS with one workspace and private data beneath it. A file write accepted by the named user was refused by default. The file reader omitted both users’ data, and revocation for default left the named user’s workspace approval intact.
- [x] 2.3 @integration (agent) Exercise the protected filesystem tree with active and missing paths -> All five exclusion fixtures passed on macOS. The new case checked a reserved parent that starts missing, a sibling and the selected leaf, both before and after provisioning. Private verification refused the sibling and substitution of the observed tree. Existing link, volume-root, ambiguous-path and ordinary single-directory checks stayed green.

## 3. Confine session actions [critical]

- [x] 3.1 @e2e (agent) Create conversations and notes, fork and purge or forget material in one profile -> Two real project stores held distinct sessions and notes for the same owner. Forking the other user’s session failed. A local fork and forget succeeded and the original note and history survived. The first run exposed two extra fixture path components in the shutdown scan. With that depth included, both local stores passed the full cleanup check.
- [x] 3.2 @integration (agent) Confirm a document after changing the default or the chosen user -> The preview printed an explicit default selection. Changing the remembered user caused a confirmation without that override to refuse publication. Repeating it with the original user saved the intended passage only. A unit check also verified that identical document bytes do not share a proof across users.

## 4. Show the separation

- [x] 4.1 @runtime (agent) Inspect the terminal at practical widths -> The app rendered a stable user through a conversation style change at 28, 38, 80 and 120 columns. The compact header preserved both names and the existing 64-character conversation profile case passed at 80 columns. The status text used separate labels for the two choices.
- [x] 4.2 @regression (agent) Check help, published guidance and affected packages -> On macOS all 17 selected application checks and five platform checks passed. This included installed help and command coverage, two native terminal cases and the committed export fixtures. All-target all-feature host Clippy for kuru and kuru-platform, documentation formatting, lint, VitePress build, local links, anchors and repository metadata passed. The test linker warned of large unwind tables. No live account was used. Linux and Windows native execution remains for CI. Scheduled check-ins are absent on this branch.

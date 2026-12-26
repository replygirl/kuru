# Tasks

## 1. Preserve authority across storage locations

- [x] 1.1 Retain the existing lease through checked native reads and publication, account pinning, refresh intent and logout. Fail closed when an existing marker, root identity or native service cannot be checked. Verify stale-marker and wrong-directory refusal.
- [x] 1.2 Move a checked legacy record under the same lease. Verify the generation in full before replacing the private file. Exercise interruption on both sides of publication and repeated recovery without replay.
- [x] 1.3 Ensure status, doctor and API-key reads keep their observational and independent behavior. Keep the private file only when the host lacks a facility. Check pure reads and explicit API-key access.

## 2. Surface and verify sign-in behavior

- [x] 2.1 Show location and refusal guidance on each sign-in and status surface and update the auth, privacy and threat-model guidance.
- [x] 2.2 Verify locked, denied and unavailable paths without changes or network dispatch. Exercise duplicate refresh and logout races through independent clients.
- [x] 2.3 Add a loopback native login, refresh, restart and sign-out sequence in CI with a synthetic Kuru namespace, no provider credentials and no leaked token bytes in private files.
- [x] 2.4 Run platform and connector coverage at the affected boundaries, native terminal and CLI checks, format, lint, type, repository, docs and Cospec checks. Name unrun checks and native evidence separately.

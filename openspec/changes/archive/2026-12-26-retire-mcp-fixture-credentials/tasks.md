# Tasks

## 1. Test the existing behavior

- [x] 1.1 Prove that two independent private fixtures for one project and alias use distinct accounts, and reopening the same fixture uses the same account.
- [x] 1.2 Retire the synthetic refused-refresh generation before checking diagnostics. Verify the account is empty and run the metadata login, refresh, use and logout case beside it.

## Observed checks

Two independent private fixtures under the same project selected the same native manifest account before the change. The new assertion failed in `lock_is_project_alias_bound_and_serializes_without_secret_bytes`. It then passed together with the real refused-refresh cleanup and metadata browser and device login, refresh, execution and logout cases on macOS. The private fixtures used synthetic credentials and loopback servers only.

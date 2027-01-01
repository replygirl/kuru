# Tasks

## 1. Windows installer recovery

- [x] 1.1 Add a Windows filesystem regression that starts with pending cleanup and suspends installer recovery on a delete-sharing reader. Verify release, timeout, rebound, refused deletion and changed installation using checked receipts and file contents.
- [x] 1.2 Share the existing bounded observation with trusted installer recovery after reconciling publication. Verify with Windows-target lint, update protocol tests and the existing large-helper installer scenario in native CI.
- [x] 1.3 Clarify recovery confirmation and retained evidence in the installation and verification guides. Verify formatting, site build and links. The archive commit follows this one.

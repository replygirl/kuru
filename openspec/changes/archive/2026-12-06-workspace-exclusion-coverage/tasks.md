# Tasks

## 1. Private workspace behavior

- [x] 1.1 Exercise sibling activation, nested revalidation, and omission of a
  captured private config in the core configuration tests.
- [x] 1.2 Exercise invalid reservations and volume-root candidates in platform
  directory exclusion tests.
- [x] 1.3 Exercise absent and rejected credential contexts in connector
  canary tests without contacting a provider.

All 13 focused tests passed on macOS arm64. The native Windows coverage
result is checked by the PR's existing CI gate.

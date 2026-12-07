# Tasks

## 1. Make signing identity selection explicit

- [x] 1.1 Make the keychain searchable, select the exact valid identity and restore the prior list. ShellCheck and all six delivery signing tests passed on macOS. The script fixture exercised six outcomes, including missing and ambiguous identities.
- [x] 1.2 Document the expected PKCS#12 contents and the distinction between import and a valid signing identity. Repository tooling and the documentation build, content and link checks passed.

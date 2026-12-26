## 1. Validate before mutation

- [x] 1.1 Check the selected package name, owner and semantic version against public metadata. Exercise owner and ordering failures in isolated fixtures. Document first setup and what the preflight can check.
- [x] 1.2 Preserve exact package integrity from the verified candidate. Reject changed bytes and inventory gaps in local fixtures. Describe the selected artifact and its verified origin.

## 2. Reconcile on publication

- [x] 2.1 Publish missing versions with a pinned client and no package scripts. Exercise partial completion, stale retries and ambiguous replies in a loopback registry. Document recovery and supported installation steps.
- [x] 2.2 Connect the protocol only to Release with dedicated publishing authority. Reject broader grants, ordering errors, changed pins and artifact substitutions in workflow tests. Document authorization and the absence of local publishing.

## 3. Verify integration

- [x] 3.1 Run the release, package, documentation and static gates. Retain explicit pending hosted evidence.

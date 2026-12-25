# Verification

## 1. Packaging selection [critical]

- [x] 1.1 @integration (agent) Compare Git trees changing release settings, dependency settings and bundled asset manifests -> The isolated Git planner test passed. Adding or removing release sections or a package override chose one packaging worker per host. A mixed test-profile edit kept all four test owners. A test-only edit left packaging off. Both bundled manifests triggered packaging. The existing native workflow contract passed.
- [x] 1.2 @e2e (agent) Exercise actual packaging at the shipping limit and check workflow syntax -> On macOS the production packager rejected a 146,111,392-byte preview for expanded size. The ordinary optimized rebuild matched the smaller 118,794,944-byte input exactly. It packaged at 85,478,205 bytes and passed installation and self-update. Actionlint, ShellCheck, repository checks, test Clippy and docs checks passed.
- [~] 1.3 @runtime (agent) Run a selected PR through GitHub Actions on Ubuntu, macOS and Windows -> defer: The GitHub-hosted package workers require a submitted PR changing one of the selected inputs. Check their Linux, macOS and Windows results on the bundled model change.

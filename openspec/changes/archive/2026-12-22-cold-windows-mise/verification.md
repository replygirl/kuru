# Verification

## 1. Runner tool installation [critical]

- [x] 1.1 @integration (agent) compare selections using CI's locked mise install and check the workflows -> All 33 workflow uses pin upstream 409a78585f16b1cb5a75497118d8054c35839b01. The CI version's locked monorepo dry run selected only Rust and Cospec as requested. Tooling lint and the delivery repository checks passed.
- [~] 1.2 @runtime (agent) run the PR workflow on GitHub windows-latest and windows-11-arm -> defer: the hosted Windows jobs run after push. Run 51159678596 demonstrated the old verified download failing at unzip before tool installation.

# Verification

## 1. macOS signing on a hosted runner

- [ ] 1.1 @runtime (agent) Run the delivery signing fixture on hosted macOS CI and check selection, signer arguments and restored search paths -> pending
- [~] 1.2 @integration (agent) Sign using the production identity and receive an accepted notarization on the macOS Release runner -> defer: requires the corrected script in a fresh Release dispatch after merge

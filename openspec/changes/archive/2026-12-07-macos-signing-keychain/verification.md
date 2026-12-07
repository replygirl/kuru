# Verification

## 1. macOS signing on a hosted runner

- [x] 1.1 @runtime (agent) Run the delivery signing fixture on hosted macOS CI and check selection, signer arguments and restored search paths -> [macOS partition 2](https://github.com/replygirl/kuru/actions/runs/47886749153/job/146866374537) reported the signing fixture passed at 18:17 UTC. The partition later failed in an independent stopped-memory scan control.
- [~] 1.2 @integration (agent) Sign using the production identity and receive an accepted notarization on the macOS Release runner -> defer: requires the corrected script in a fresh Release dispatch after merge

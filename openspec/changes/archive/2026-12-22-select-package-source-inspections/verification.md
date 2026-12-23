# Verification

## 1. Source inspection [critical]

- [x] 1.1 @integration (agent) replay real Git trees containing a source reader and a fixture-only path -> The failing Git-tree fixture initially returned only `changed_again`. After the change it also selected `source_contract`, left out the asset-only fixture, and ran the full owner after an unmapped helper change.
- [x] 1.2 @regression (agent) check the actual runtime declaration changes and run the delivery suite -> Replaying 7bfdabe9 to a16170a7 now discovers the async cleanup assertion beside the declaration test. Replaying e71de9e3 to 0f51d669 includes the terminal cleanup check among 112 names. The host delivery suite passed 506 with two ignored. Delivery lint, tooling and documentation checks passed.
- [~] 1.3 @runtime (agent) observe the proposed merge in GitHub Actions on Ubuntu, macOS and Windows -> defer: The new revision of the selector PR runs after push. Check the required statuses on its new head.

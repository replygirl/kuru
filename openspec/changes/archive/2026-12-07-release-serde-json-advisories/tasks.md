# Tasks

## 1. Patch the workspace JSON dependency

- [x] 1.1 Pin serde_json 1.0.157 and regenerate its lock entry. The locked delivery build compiled 1.0.157, matching the dependency inventory.
- [x] 1.2 Run the release advisory scan against a refreshed database. The scan of 577 dependencies against RustSec revision `3fb8d8a3cefedbe6f98a6ecea0b2af55080e800b` passed with zero findings.

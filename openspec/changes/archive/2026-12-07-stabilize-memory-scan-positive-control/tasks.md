# Tasks

## 1. Deterministic compressed-data scan controls

- [x] 1.1 Replace random inline and LONGTEXT marker generation in `packages/kuru-memory/src/store/engine_contract_tests.rs` with a deterministic pair and assert global four-byte uniqueness including three-byte guards on both sides; preserve the existing positive and negative scan assertions.
- [x] 1.2 Three independent local macOS cold-store runs passed. Each found the full inline marker in both the source and served copy, and all host-path and credential assertions passed. Rust formatting passed.

# Tasks

## 1. Compiler and libraries

- [x] 1.1 Align compiler pins and regenerate the root tool lock, then confirm the active rustc and cross-target components.
- [x] 1.2 Resolve all direct stable crate pins and compatible transitives, regenerate Cargo.lock, and verify registry and feature constraints including the Linux keyring paths.
- [x] 1.3 Reconcile consumer compatibility, archive writer metadata, notices and docs, then run host and Windows static checks and delivery tooling checks.
- [x] 1.4 Check the integrated dependency graph with RustSec and exercise the affected behavior, recording local evidence and the distinct CI gates.

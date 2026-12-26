# Design

## Context

Existing installations enforce a fixed maximum on the expanded inventory as well as the compressed download. Improving compression alone cannot bring a 146 MB executable under that ceiling.

## Decisions

Keep thin LTO, one code generation unit and stripped release binaries. Prefer small machine code in the application. Keep the SHA-256, DEFLATE and Whisper implementation crates at their normal speed setting. Check the existing archive and installed-runtime acceptance with the actual executable.

## Operational surface

Existing release and installation jobs build on native macOS, Linux and Windows runners with pinned Rust and verified engine inputs. No listener, service, container, network request, signing key or other secret is added.

## Risks / Trade-offs

Size optimization can cost CPU time. Preserve the fast paths for large inputs. Exercise speech and cold startup and retain the native opening budgets. Keep all architecture-specific install and previous-version checks.

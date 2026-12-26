# Proposal

## Why

One flat API endpoint forces people who use several compatible providers to rewrite their settings or repeat connection details on every command. Choosing a named route should use the intended credentials and retain the checks that protect the built-in routes.

## What Changes

- Accept named provider sections for the existing Responses protocol. Keep the model and effort at the top level and preserve per-provider saved choices.
- Merge the built-in Responses section and the original flat keys consistently. Refuse ambiguity, malformed inactive routes and selection of an undefined route.
- Keep workspace review, managed constraints, authorized variable resolution, display redaction and model accounting aligned with the selected route.
- Explain inactive routes in local diagnostics without reading their keys. Verify commands against isolated HTTP servers.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `configuration-schema` covers strict layered connection sections and parser parity.
- `workspace-trust` binds the selected destination to its supplying layers before activation.
- `provider-tools` resolves one credential and protocol path for a named invocation.
- `local-diagnostics` accounts for configured routes that were left unused.

## Impact

Core configuration, model route identity, the provider factory, runtime metadata, CLI selection, auth and doctor, terminal settings, schema, documentation and isolated tests. No new transport, credential backend, database record or service operation. Model assumptions and further protocols follow this route boundary independently.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior

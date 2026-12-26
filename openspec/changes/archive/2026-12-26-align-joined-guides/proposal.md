# Proposal

## Why

The FAQ still lists four frameworks. The authentication and privacy guides omit plain terminal choices and can give the impression that a configured backup provider never receives project context.

## What Changes

- `apps/kuru-docs/guide/faq.md` covers current providers, modes, local users, privacy and plain chat.
- `apps/kuru-docs/guide/authentication.md` explains destination review, deliberate fallback and model discovery.
- `apps/kuru-docs/concepts/data-privacy.md` identifies where requests, credentials and terminal history can go.
- `apps/kuru-docs/concepts/threat-model.md` describes the boundaries between connections and authorized retries.
- `apps/kuru-docs/reference/configuration.md` includes the Messages overload response and its retry conditions.

## Impact

People choosing a provider or reviewing a sharing decision get consistent guidance. Only public documentation changes.

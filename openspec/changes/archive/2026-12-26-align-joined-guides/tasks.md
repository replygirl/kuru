# Tasks

## 1. Match terminal and provider behavior

- [x] 1.1 Reconcile the FAQ and authentication guide with the built-in mode list, session selection, login controls, plain choices and provider startup checks in the current sources.
- [x] 1.2 Check privacy, threat and configuration guidance against destination confirmation, key rotation, provider fallback, Messages rejections and local and remote data paths.
- [x] 1.3 Run `mise run docs:check` to verify formatting, lint, site build, links and anchors across all revised pages.

Checked `Mode::ALL`, `set_mode`, the plain menu and destination choices in `ui/plain`, the login and API destination checks in `authentication`, fallback in `engine/routes/chain.rs` and retry rules in `providers/diagnostics.rs`. `mise run docs:check` passed offline, including the rendered site, local links and anchors. Confirmed the revised guidance appears in the rendered HTML for all five pages. This documentation review used no live credentials or provider requests.

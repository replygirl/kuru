# Spec Delta

## ADDED Requirements

### Requirement: Optional deliberation tier

The native parser and schema SHALL accept one closed optional Codex deliberation pair with a model and optional effort. The tier MUST obey managed limits, preserve unknown capabilities and leave other providers alone. Personal part choices and mode choices outrank the tier. The tier outranks project selection only for deliberation.

#### Scenario: Ordered resolution
- **WHEN** a person's per-part setting, a mode declaration, a tier and a project selection are all set
- **THEN** removal exposes each successive choice during deliberation. Speaking skips the tier even after a removal.

#### Scenario: A malformed or prohibited setting
- **WHEN** a tier contains an extra field, a positional array or an effective pair that conflicts with managed limits
- **THEN** Kuru rejects it before provider dispatch.

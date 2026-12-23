# Spec Delta

## MODIFIED Requirements

### Requirement: Client registration uses supported mechanisms in stable order

Kuru SHALL prefer alias-specific preregistration, then a configured HTTPS Client ID Metadata Document when advertised. Kuru MUST use the exact configured metadata URL as a public client ID during login, storage, validation, refresh and revocation, without normalization or a client secret. Kuru MUST bind registered client information to the exact alias, canonical resource and issuer, and store returned client secrets only through the native secret store.

#### Scenario: Compatibility registration

- **WHEN** neither client identity is configured and the issuer advertises a registration endpoint
- **THEN** Kuru MAY use deprecated compatibility Dynamic Client Registration with `application_type` set to `native` and MUST NOT invent a universal client identifier or submit registration to an unadvertised endpoint

#### Scenario: Advertised registration choices overlap
- **WHEN** an alias has valid preregistered client information and its issuer also advertises CIMD and DCR
- **THEN** Kuru uses the configured registration and performs neither metadata-document fallback nor dynamic registration

#### Scenario: No registration mechanism is usable
- **WHEN** no configured registration is valid and the issuer advertises neither a usable configured CIMD nor DCR
- **THEN** login stops with setup guidance before authorization and stores no client or token material

#### Scenario: Public metadata client consumes a stored grant
- **WHEN** an issuer advertises metadata support and a browser or device flow uses an HTTPS document URL with an explicit default port
- **THEN** the original spelling is the client identity for authorization, token exchange, status, refresh, protected use and logout, with no registration POST or client secret

#### Scenario: Configured metadata is unsupported
- **WHEN** an alias declares a metadata identity but the issuer omits support even while advertising dynamic registration
- **THEN** Kuru refuses login before issuing authorization requests or storing credentials

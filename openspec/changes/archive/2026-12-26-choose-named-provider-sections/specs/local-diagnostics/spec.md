## ADDED Requirements

### Requirement: Explain unused provider connections

When provider sections are present but unused, doctor SHALL report one fixed informational finding and auth SHALL explain how to select a route for inspection. Both commands MUST NOT resolve unused target references or read inactive credential variables. Doctor MUST keep configured names, destinations and values out of diagnostics.

#### Scenario: Inspect a setup with multiple providers

- **WHEN** two routes coexist and only one is selected
- **THEN** a local check reports the selected route's availability under existing authorization rules and explains how to check another
- **AND** unselected connections cause no requests or credential reads.

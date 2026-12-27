## ADDED Requirements

### Requirement: Check upstream evidence before refreshing engine pins

The maintainer refresh procedure MUST check the proposed upstream archives against the selected Dolt release, source revision and published signatures or attestations. It SHALL require successful verification of applicable evidence before accepting the pins, distinguish a successful search with no evidence from an unavailable search, and preserve the ordinary offline build and provisioning paths.

#### Scenario: Upstream supplies evidence

- **WHEN** public Dolt artifact attestations cover a candidate upstream archive
- **THEN** each applicable attestation must verify for that publisher, source and archive before a receipt identifies the target and digest as verified

#### Scenario: No upstream evidence found

- **WHEN** the release and archive checks succeed and a complete public search returns no applicable signatures or attestations
- **THEN** the maintainer records the absence for that digest without inferring endorsement or making later installations repeat the search

#### Scenario: Evidence cannot be established

- **WHEN** a source, name, archive or digest differs, a lookup is incomplete, an offered signature is unsupported or any verification fails
- **THEN** the refresh stops without accepting the pins or issuing a partial success receipt

#### Scenario: Kuru builds the engine

- **WHEN** the manifest includes an engine built by Kuru from pinned sources
- **THEN** its archive remains subject to the reproducible build checks and receives no upstream archive claim

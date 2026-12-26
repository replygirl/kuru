## ADDED Requirements

### Requirement: Authorship of a public relationship reply

Each relationship kind MAY keep an independent voice, leave the public reply to individual members, or require matching current proposals. For joint speech the approved level SHALL be the smallest positive bid among all current members agreeing on one exact bounded statement for the same relationship. Unsupported declarations MUST fail before dispatch.

#### Scenario: A partial agreement

- **WHEN** two or more members make a joint bid and at least one current member abstains or supplies different words
- **THEN** the relationship has no joint bid
- **AND** their individual bids remain independent

#### Scenario: Agreement before the answer

- **WHEN** all members submit the same statement for this relationship
- **THEN** one candidate may compete at the least of their current joint levels under the ordinary eligibility and voice policy

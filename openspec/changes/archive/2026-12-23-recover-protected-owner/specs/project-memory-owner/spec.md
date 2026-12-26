## ADDED Requirements

### Requirement: Private starter recovery input
An elected starter SHALL send any requested recovery key only on its existing private lifetime pipe. Receipt, truncation and departure SHALL be distinct. Ordinary starters MUST send no extra bytes. A failed start MAY carry a typed memory key refusal only for the corresponding starter. This diagnostic grants no authority and SHALL contain no credential, starter token or user text.

#### Scenario: A short input
- **WHEN** a recovery starter closes its pipe before the complete fixed-width input arrives
- **THEN** the owner cannot initialize or open memory from partial input

#### Scenario: Departure after recovery
- **WHEN** a recovery starter departs after delivering the input
- **THEN** the same owner lifecycle rules apply and existing clients keep their attachments

#### Scenario: Refusal correlation
- **WHEN** a starter observes an owner failure
- **THEN** a matching refusal retains its typed guidance, while a missing, damaged or differently tagged record grants no access and cannot misstate another owner's key result

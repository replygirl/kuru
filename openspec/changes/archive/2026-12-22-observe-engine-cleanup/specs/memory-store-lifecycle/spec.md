# Spec Delta

## ADDED Requirements

### Requirement: Observe retained resources during shutdown

Every pool SHALL stop admitting work before awaiting a group drain. A falling connection count may renew only that pool's drain. Retained native cleanup and final log drainage SHALL continue on verified progress in their own phase. A stall SHALL NOT grant authority over a foreign process, prove session absence or permit early release of the lifecycle lease.

#### Scenario: Progress across multiple pool windows
- **WHEN** connections return successively while a sibling pool is stuck
- **THEN** each pool receives its own silence window, and a stalled drain can use the owned engine fallback only with a second checked drain after reap

#### Scenario: Retained children and output
- **WHEN** a retained Job sheds members or a final log reader consumes more bytes
- **THEN** the corresponding wait continues while advancing, and repeated observations of an unchanged handle do not prolong it

#### Scenario: Cleanup stalls
- **WHEN** the exact supervisor fails to exit after its lifetime closes
- **THEN** the caller reports delayed shutdown and the retained reaper holds its resources until the actual exit

## ADDED Requirements

### Requirement: Read one bounded desktop image

The platform package SHALL expose a safe image read for macOS, Linux and Windows. It SHALL request only image representations, cap copying and streams, and release owned native resources on success and failure.

#### Scenario: Desktop image transfer

- **WHEN** the native clipboard offers a supported representation
- **THEN** Kuru returns bounded image bytes from the selected desktop without invoking a clipboard executable or opening a file from the clipboard

#### Scenario: Unavailable or stalled source

- **WHEN** the desktop cannot supply an image or a peer stops responding during a stream
- **THEN** the native operation reports failure without exposing the clipboard, requesting another permission, or blocking terminal input

#### Scenario: Native isolation

- **WHEN** the platform runs its clipboard fixture
- **THEN** a dedicated pasteboard, display or window station supplies a known image and the ordinary user clipboard remains untouched

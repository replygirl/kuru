## ADDED Requirements

### Requirement: Decode a bounded voice attachment in memory

The speech connector SHALL normalize an explicitly supplied supported voice recording to the existing mono signal without retaining its metadata, invoking an external decoder, contacting a service or using a device.

#### Scenario: A channel hands over a supported voice recording
- **WHEN** the message contains one supported voice track within the compressed and decoded limits
- **THEN** Kuru SHALL produce bounded 16 kHz mono samples for the ordinary recognition interface without storing the attachment

#### Scenario: Unsafe or ambiguous media
- **WHEN** the input is too large, invalid, unsupported or ambiguous, or exceeds the duration, channel or rate limits while decoding
- **THEN** Kuru SHALL refuse the recording without a partial result, logging attachment data or automatically sending it elsewhere

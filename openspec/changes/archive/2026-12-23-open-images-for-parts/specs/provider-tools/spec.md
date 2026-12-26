## ADDED Requirements

### Requirement: Open project images for an authorized actor

Kuru SHALL offer `image_read` to permitted parts with a compatible subscription route, enforcing both image and file-read rules against the same verified target. It SHALL keep nested instruction review independent, apply the attachment media limits, and expose bounded metadata on ordinary output surfaces. Only the caller's typed result may carry pixels.

#### Scenario: Deny and approval precedence

- **WHEN** either selector denies the path or requires approval
- **THEN** denial wins over approval and allow, approval wins over allow, and a caller without the required foreground approval receives a typed refusal

#### Scenario: Changed facts and nested instructions

- **WHEN** a requested image has acquired nested instructions or its target changes during review
- **THEN** actor access remains subject to the instruction gate and checked target, and a failed review or a changed target releases no image

#### Scenario: Direct tool refusal

- **WHEN** `kuru tool image_read` or `kuru tool lsp` needs a foreground grant or hits an explicit denial
- **THEN** it leaves stdout empty, exits with status 3 and reports the tool name, message and corresponding `permission_required` or `permission_denied` error in the final JSON line on stderr

#### Scenario: Bounded projection

- **WHEN** a bounded image needs scaling
- **THEN** its dimensions and reduction are reported and the normalized pixels are prepared once for the caller

#### Scenario: Invalid or excessive data

- **WHEN** the input is unrecognized, malformed, animated, over a file or decoded limit or would exceed the shared turn allowance
- **THEN** the call reports the matching failure without disclosing bytes or retaining a recovery handle to them

#### Scenario: Actor and receiving model

- **WHEN** a part lacks workspace authority or the actual provider request cannot support images
- **THEN** the part cannot obtain an image by proposing an unoffered call, and unsupported replay of image-bearing context fails before dispatch

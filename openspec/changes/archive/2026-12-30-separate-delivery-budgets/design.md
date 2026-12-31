# Design

## Context

v0.13.1 and earlier receivers check both compressed and expanded contents.
They cannot learn a new ceiling from the package they are about to reject.
The next release therefore has to reach those installations first. The last
Linux x64 CI build had 1,052,672 bytes of expanded room.

## Goals / Non-Goals

Restore useful debugging and faster local token estimation while keeping
the public upgrade path intact. Preserve private copies, archive validation,
recovery and the workspace coverage requirement. No version-dependent build
scripts, second distribution or new runtime knobs.

## Decisions

Use independent bounds for signing and publishing, untrusted incoming images,
and private compiler images. The existing 128 MiB package budget makes the
first transition possible. The 512 MiB client allowance leaves room above
a planned 256 MiB package budget without accepting an unbounded download or
decompression. Allow up to 1 GiB for compiler metadata, local Windows recovery
and the corresponding test fixtures. These are ceilings, never preallocations
for an unmeasured stream. Keep legacy Windows helper retirement at 128 MiB.

On macOS Arm64 the current profile took 228 ms to choose the fitting history
prefix. Optimizing the tokenizer and regex dependencies brought it to 90 ms
for the identical 57 messages and added 192,816 executable bytes. A blanket
speed build exceeded the old updater limit. Keep full engine assets and tune
only the measured libraries during this transition.

## Operational surface

Native coverage and PR batches share line tables and keep the existing
instrumentation and 95% gate. Release packaging enforces the public budget
even when installers can read larger inputs. No changes to endpoints, runners,
release authorization or credentials.

## Integration contract

The public predecessor must consume the exact CLI for each supported target.
Keep its core and support inventory, immutable checksums, and existing
predecessor selection. Retain separate checks for the shell and native
receivers on the high side of 128 MiB. The Windows installer must recognize
older completed receipts after a large local image has been replaced.

## Risks / Trade-offs

A target could grow more than the macOS trial. Run native package acceptance
before merge and adjust the optimization scope if necessary. Retain explicit
upgrade instructions for clients that miss the transition. Raising only the
publisher budget before an actual compatible release would strand them.

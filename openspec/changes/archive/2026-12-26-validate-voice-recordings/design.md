# Design

## Context

The existing reader is optimized for playback. It can recover from corrupt pages or lose an ending when a seek-based MP3 duration estimate is wrong. Seeking in Matroska also permits repeated visits to the same metadata. The live WebM layout can report an unexpected end after the last complete block.

## Decisions

Check Ogg page integrity, ordering and completion independently of the decoder. Use the forward-only reader for streaming formats and guard against skipped MP3 bytes. Only the MP4-specific probe may seek so it can read a trailing movie index. Check WebM element boundaries and count the expected audio packets before accepting a streaming end. Continue to use the existing pinned demuxers, codecs, packet bounds and mono conversion.

## Integration contract

The caller passes a bounded recording and optional exact MIME type on a blocking worker. A successful call returns signed mono samples at 16 kHz. Failure discards partial output. Fixtures create synthetic silence or sample values in memory and exercise the public entry point. No microphone, real messages, authentication, storage or new dependencies are involved.

## Risks / Trade-offs

Validation adds bounded linear scans to some formats. Ambiguous layouts must be refused without returning a partial clip. A format without continuity data cannot prove whether an entire intact packet was intentionally omitted upstream. Seekable MP4 remains necessary for common layouts. Keep metadata and untrusted codec diagnostics private.

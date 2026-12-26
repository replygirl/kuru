//! Voice messages must be contiguous. A playback decoder may otherwise
//! resynchronize and silently omit a damaged part of the recording.
use anyhow::{Context, Result, ensure};
use symphonia::core::{checksum::Crc32, io::Monitor};

pub(super) fn ogg(mut bytes: &[u8]) -> Result<()> {
    let mut stream = None;
    let mut sequence = 0_u32;
    let mut continued = false;
    let mut ended = false;
    while !bytes.is_empty() {
        let header = bytes.get(..27).context("short Ogg page")?;
        let flags = header[5];
        ensure!(
            !ended
                && header.starts_with(b"OggS\0")
                && flags & !7 == 0
                && (flags & 2 != 0) == stream.is_none()
                && (flags & 1 != 0) == continued,
            "invalid Ogg header"
        );
        let serial = &header[14..18];
        ensure!(
            *stream.get_or_insert(serial) == serial && header[18..22] == sequence.to_le_bytes(),
            "Ogg sequence gap"
        );
        sequence += 1;
        let body = 27 + usize::from(header[26]);
        let lacing = bytes.get(27..body).context("short Ogg segment table")?;
        let size = body + lacing.iter().copied().map(usize::from).sum::<usize>();
        let (page, rest) = bytes.split_at_checked(size).context("short Ogg payload")?;
        let mut crc = Crc32::new(0);
        crc.process_buf_bytes(&page[..22]);
        crc.process_buf_bytes(&[0; 4]);
        crc.process_buf_bytes(&page[26..]);
        ensure!(
            header[22..26] == crc.crc().to_le_bytes(),
            "invalid Ogg checksum"
        );
        continued = lacing.last() == Some(&255);
        ended = flags & 4 != 0;
        bytes = rest;
    }
    ensure!(ended && !continued, "unfinished Ogg stream");
    Ok(())
}

// The reader reports each complete MP3 frame verbatim. Require an exact
// match after optional leading metadata and one recognized index frame.
pub(super) fn mpeg_audio<'a>(mut bytes: &'a [u8], first: &[u8]) -> Result<&'a [u8]> {
    ensure!(!first.is_empty(), "empty MPEG packet");
    while bytes.starts_with(b"ID3") {
        let header = bytes.get(..10).context("short ID3 header")?;
        let mut size = 0_usize;
        for &b in &header[6..] {
            ensure!(b < 128, "invalid ID3 size");
            size = (size << 7) | usize::from(b);
        }
        let footer = if header[3] == 4 && header[5] & 0x10 != 0 {
            10
        } else {
            0
        };
        bytes = bytes.get(10 + size + footer..).context("short ID3 tag")?;
    }
    if !bytes.starts_with(first)
        && [13, 21, 36]
            .iter()
            .any(|&at| matches!(bytes.get(at..at + 4), Some(b"Xing" | b"Info" | b"VBRI")))
    {
        // At most one Layer III frame (1440 bytes plus one padding byte).
        let offset = bytes
            .windows(first.len())
            .take(1442)
            .position(|frame| frame == first)
            .context("missing audio after index")?;
        bytes = &bytes[offset..];
    }
    Ok(bytes)
}

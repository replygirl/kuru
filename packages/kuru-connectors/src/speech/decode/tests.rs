mod containers;

use super::*;
use crate::speech::wav;
use symphonia::core::{checksum::Crc32, io::Monitor};

#[test]
fn pcm_preserves_mono_and_downmixes_stereo_before_rate_conversion() -> Result<()> {
    let expected = [1234, -793, i16::MIN, i16::MAX];
    let data = wav(&expected)?;
    assert_eq!(decode(&data, Some("audio/wav"))?, expected);
    let mut stereo = wav(&[12, 18, 24, 26, -40, -20, -10, -10])?;
    stereo[22..24].copy_from_slice(&2u16.to_le_bytes());
    stereo[24..28].copy_from_slice(&32000u32.to_le_bytes());
    stereo[28..32].copy_from_slice(&128000u32.to_le_bytes());
    stereo[32..34].copy_from_slice(&4u16.to_le_bytes());
    assert_eq!(decode(&stereo, None)?, [20, -20]);
    Ok(())
}

// One packet per Ogg page. The 20 ms Opus silence frame is used only to
// verify framing, decoding and the exact duration. No recordings are stored.
fn stream_page(serial: u32, flags: u8, sequence: u32, granule: u64, payload: &[u8]) -> Vec<u8> {
    let mut bytes = b"OggS\0".to_vec();
    bytes.push(flags);
    bytes.extend_from_slice(&granule.to_le_bytes());
    bytes.extend_from_slice(&serial.to_le_bytes());
    bytes.extend_from_slice(&sequence.to_le_bytes());
    bytes.extend_from_slice(&[0, 0, 0, 0, 1, payload.len() as u8]);
    bytes.extend_from_slice(payload);
    let mut crc = Crc32::new(0);
    crc.process_buf_bytes(&bytes);
    bytes[22..26].copy_from_slice(&crc.crc().to_le_bytes());
    bytes
}

fn ogg_opus(tracks: &[u32]) -> Vec<u8> {
    let payloads = [
        (2, 0, b"OpusHead\x01\x01\0\0\x80\xbb\0\0\0\0\0".as_slice()),
        (0, 0, b"OpusTags\x04\0\0\0Test\0\0\0\0".as_slice()),
        (0, 960, &[0xf8, 0xff, 0xfe][..]),
        (0, 1920, &[0xf8, 0xff, 0xfe][..]),
        (4, 2880, &[0xf8, 0xff, 0xfe][..]),
    ];
    let mut bytes = Vec::new();
    for (sequence, (flags, granule, payload)) in payloads.iter().enumerate() {
        for &serial in tracks {
            bytes.extend(stream_page(
                serial,
                *flags,
                sequence as u32,
                *granule,
                payload,
            ));
        }
    }
    bytes
}

#[test]
fn an_ogg_opus_voice_message_reaches_the_same_sample_format() -> Result<()> {
    let bytes = ogg_opus(&[42]);
    let samples = decode(&bytes, Some("audio/ogg"))?;
    assert_eq!(samples.len(), 960);
    assert!(samples.iter().all(|s| s.unsigned_abs() <= 1));
    Ok(())
}

#[test]
fn mpeg_audio_has_the_same_duration_after_mono_conversion() -> Result<()> {
    // Four silent MPEG-1 Layer III frames with empty side information.
    let mut frame = [0_u8; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
    let samples = decode(&frame.repeat(4), Some("audio/mpeg"))?;
    assert_eq!(samples.len(), (4 * 1152 * SAMPLE_RATE).div_ceil(44_100));
    assert!(samples.iter().all(|s| s.unsigned_abs() <= 1));
    Ok(())
}

#[test]
fn clip_with_two_simultaneous_voice_tracks_is_refused() {
    let bytes = ogg_opus(&[42, 43]);
    assert!(decode(&bytes, Some("audio/ogg")).is_err());
}

#[test]
fn fractional_intervals_span_packet_boundaries_without_drift() -> Result<()> {
    let mut output = Mono::default();
    for _ in 0..100 {
        output.push(44100, 1, &[31; 441])?;
    }
    assert_eq!(output.finish()?, vec![31; SAMPLE_RATE]);
    let mut low = Mono::default();
    low.push(8000, 1, &[42, -100])?;
    assert_eq!(low.finish()?, [42, 42, -100, -100]);
    let mut edge = Mono::default();
    edge.push(48000, 1, &[3, 6, 9, 13])?;
    assert_eq!(edge.finish()?, [6, 13]);
    Ok(())
}

#[test]
fn malformed_unexpected_or_excessive_input_yields_no_partial_audio() -> Result<()> {
    let wav = wav(&[1, 2, 3, 4])?;
    for clip in [
        &[][..],
        b"secret marker",
        b"RIFFsecret marker",
        &wav[..wav.len() - 1],
    ] {
        let error = decode(clip, None).unwrap_err();
        assert!(!format!("{error:#}").contains("secret marker"));
        assert!(error.to_string().contains("type a message"));
    }
    assert!(decode(&wav, Some("audio/ogg")).is_err());
    assert!(decode(&vec![0; MAX_ATTACHMENT_BYTES + 1], None).is_err());
    let mut output = Mono::default();
    assert!(output.push(0, 1, &[1]).is_err());
    assert!(output.push(16000, 3, &[1, 2, 3]).is_err());
    output.push(16000, 1, &[1])?;
    assert!(output.push(48000, 1, &[1]).is_err());
    output.samples.resize(MAX_SAMPLES, 0);
    assert!(output.push(16000, 1, &[2]).is_err());
    assert!(Mono::default().finish().is_err());
    Ok(())
}

#[test]
fn a_truncated_or_corrupted_voice_message_never_yields_a_partial_request() {
    let mut bytes = ogg_opus(&[42]);
    for tail in 1..=31 {
        assert!(
            decode(&bytes[..bytes.len() - tail], Some("audio/ogg")).is_err(),
            "tail = {tail}"
        );
    }
    let end = bytes.len();
    bytes[end - 32] ^= 4;
    assert!(decode(&bytes, Some("audio/ogg")).is_err());
}

#[test]
fn missing_middle_ogg_page_is_never_concealed() {
    let mut bytes = ogg_opus(&[42]);
    let end = bytes.len();
    bytes.drain(end - 62..end - 31);
    assert!(decode(&bytes, Some("audio/ogg")).is_err());
}

#[test]
fn variable_bitrate_mp3_preserves_frames_after_the_initial_large_packets() -> Result<()> {
    let mut large = [0_u8; 417];
    large[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
    let mut small = [0_u8; 104];
    small[..4].copy_from_slice(&[0xff, 0xfb, 0x10, 0]);
    let data = [large.repeat(20), small.repeat(64)].concat();
    let samples = decode(&data, Some("audio/mpeg"))?;
    assert_eq!(samples.len(), (84 * 1152 * SAMPLE_RATE).div_ceil(44_100));
    Ok(())
}

#[test]
fn incomplete_or_skipped_mpeg_frame_refuses_the_clip() {
    let mut frame = [0_u8; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
    let mut clip = frame.repeat(6);
    assert!(decode(&clip[..clip.len() - 1], Some("audio/mpeg")).is_err());
    clip[3 * frame.len()] = 0;
    assert!(decode(&clip, Some("audio/mpeg")).is_err());
}

#[test]
fn indexed_mp3_still_allows_leading_and_trailing_tags() -> Result<()> {
    let mut frame = [0_u8; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
    let mut index = frame;
    index[36..40].copy_from_slice(b"Xing");
    index[43] = 1;
    index[47] = 4;
    let mut tagged = b"ID3\x04\0\0\0\0\0\0".to_vec();
    tagged.extend(index);
    tagged.extend(frame.repeat(4));
    tagged.extend(b"TAG");
    tagged.extend([0; 125]);
    let samples = decode(&tagged, Some("audio/mpeg"))?;
    assert_eq!(samples.len(), (4 * 1152 * SAMPLE_RATE).div_ceil(44_100));
    Ok(())
}

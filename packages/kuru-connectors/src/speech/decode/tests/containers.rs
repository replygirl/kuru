//! Synthetic silent packets inside complete audio containers.
use super::*;

fn element(id: u32, value: &[u8]) -> Vec<u8> {
    let start = id.leading_zeros() as usize / 8;
    let mut bytes = id.to_be_bytes()[start..].to_vec();
    assert!(value.len() < 0x3fff);
    bytes.extend((0x4000 | value.len() as u16).to_be_bytes());
    bytes.extend(value);
    bytes
}

fn container(id: u32, body: &[u8], unknown: bool) -> Vec<u8> {
    let mut bytes = element(id, body);
    if unknown {
        // Live muxers can omit the final size of the Segment or Cluster.
        bytes[4..6].copy_from_slice(&[0x7f, 0xff]);
    }
    bytes
}

fn webm(live_segment: bool, live_cluster: bool) -> Vec<u8> {
    let ebml = element(0x1a45dfa3, &element(0x4282, b"webm"));
    let info = element(
        0x1549a966,
        &[element(0x4d80, b"test"), element(0x5741, b"test")].concat(),
    );
    let track = [
        element(0xd7, &[1]),
        element(0x73c5, &[1]),
        element(0x83, &[2]),
        element(0x86, b"A_OPUS"),
        element(0x63a2, b"OpusHead\x01\x01\0\0\x80\xbb\0\0\0\0\0"),
        element(
            0xe1,
            &[
                element(0xb5, &48_000_f64.to_be_bytes()),
                element(0x9f, &[1]),
            ]
            .concat(),
        ),
    ]
    .concat();
    let tracks = element(0x1654ae6b, &element(0xae, &track));
    let cluster = container(
        0x1f43b675,
        &[
            element(0xe7, &[0]),
            element(0xa3, &[0x81, 0, 0, 0x80, 0xf8, 0xff, 0xfe]),
            element(0xa3, &[0x81, 0, 20, 0x80, 0xf8, 0xff, 0xfe]),
        ]
        .concat(),
        live_cluster,
    );
    let segment = container(0x18538067, &[info, tracks, cluster].concat(), live_segment);
    [ebml, segment].concat()
}

#[test]
fn fixed_size_webm_opus_has_both_frames() -> Result<()> {
    let samples = decode(&webm(false, false), Some("audio/webm"))?;
    assert_eq!(samples.len(), 640);
    assert!(samples.iter().all(|s| s.unsigned_abs() <= 1));
    Ok(())
}

#[test]
fn live_webm_finishes_only_after_the_last_complete_block() -> Result<()> {
    for (segment, cluster) in [(true, true), (true, false), (false, true)] {
        let input = webm(segment, cluster);
        assert_eq!(decode(&input, Some("audio/webm"))?.len(), 640);
        for tail in 1..=9 {
            assert!(decode(&input[..input.len() - tail], None).is_err());
        }
    }
    Ok(())
}

fn atom(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut bytes = (8 + payload.len() as u32).to_be_bytes().to_vec();
    bytes.extend(kind);
    bytes.extend(payload);
    bytes
}

fn words(data: &[u32]) -> Vec<u8> {
    data.iter().flat_map(|n| n.to_be_bytes()).collect()
}

fn m4a() -> Vec<u8> {
    let ftyp = atom(b"ftyp", b"M4A \0\0\0\0M4A isom");
    // AAC-LC single channel with zero scale factor bands, then ID_END.
    let frame = [0x00, 0xc8, 0x00, 0x07];
    let mdat = atom(b"mdat", &frame.repeat(2));
    // AudioSpecificConfig 0x1408 selects AAC-LC, 16 kHz, mono.
    let esds = atom(
        b"esds",
        &[
            0, 0, 0, 0, 3, 25, 0, 1, 0, 4, 17, 0x40, 0x15, 0, 0, 4, 0, 0, 1, 0xf4, 0, 0, 1, 0xf4,
            5, 2, 0x14, 8, 6, 1, 2,
        ],
    );
    let audio = words(&[0, 1, 0, 0, 0x0001_0010, 0, 16_000 << 16]);
    let entry = atom(b"mp4a", &[audio, esds].concat());
    let table = [
        atom(b"stsd", &[words(&[0, 1]), entry].concat()),
        atom(b"stts", &words(&[0, 1, 2, 1024])),
        atom(b"stsc", &words(&[0, 1, 1, 2, 1])),
        atom(b"stsz", &words(&[0, 4, 2])),
        atom(b"stco", &words(&[0, 1, ftyp.len() as u32 + 8])),
    ]
    .concat();
    let mdia = atom(
        b"mdia",
        &[
            atom(b"mdhd", &words(&[0, 0, 0, 16_000, 2048, 0x55c4_0000])),
            atom(
                b"hdlr",
                &words(&[0, 0, u32::from_be_bytes(*b"soun"), 0, 0, 0, 0]),
            ),
            atom(
                b"minf",
                &[atom(b"smhd", &[0; 8]), atom(b"stbl", &table)].concat(),
            ),
        ]
        .concat(),
    );
    let mut tkhd = words(&[7, 0, 0, 1, 0, 2048, 0, 0, 0, 0x0100_0000]);
    let mut mvhd = words(&[0, 0, 0, 16_000, 2048, 65536, 0x0100_0000, 0, 0]);
    let identity = words(&[65536, 0, 0, 0, 65536, 0, 0, 0, 1 << 30]);
    tkhd.extend(&identity);
    tkhd.extend([0; 8]);
    mvhd.extend(identity);
    mvhd.extend([0; 24]);
    mvhd.extend(2u32.to_be_bytes());
    let trak = atom(b"trak", &[atom(b"tkhd", &tkhd), mdia].concat());
    let moov = atom(b"moov", &[atom(b"mvhd", &mvhd), trak].concat());
    [ftyp, mdat, moov].concat()
}

#[test]
fn aac_with_an_index_after_the_audio_decodes_every_frame() -> Result<()> {
    let input = m4a();
    let samples = decode(&input, Some("audio/mp4"))?;
    assert_eq!(samples.len(), 2048);
    assert!(samples.iter().all(|s| s.unsigned_abs() <= 1));
    assert!(decode(&input, Some("audio/webm")).is_err());
    Ok(())
}

#[test]
fn webm_repeated_index_entries_cannot_revisit_tags() -> Result<()> {
    use symphonia::core::io::MediaSource;

    fn index(position: u32) -> Vec<u8> {
        let target = element(0x53ab, &0x1254_c367u32.to_be_bytes());
        let offset = element(0x53ac, &position.to_be_bytes());
        let entry = element(0x4dbb, &[target, offset].concat());
        element(0x114d_9b74, &entry.repeat(16))
    }

    let mut input = webm(true, false);
    let segment = input
        .windows(4)
        .position(|s| s == 0x1853_8067u32.to_be_bytes())
        .unwrap()
        + 6;
    let position = input.len() + index(0).len() - segment;
    input.splice(segment..segment, index(position as u32));
    let values = [element(0x45a3, b"sample"), element(0x4485, &[0; 32])].concat();
    let tag = element(0x7373, &element(0x67c8, &values));
    input.extend(element(0x1254_c367, &tag));
    let reader = probe(&input)?;
    assert!(!reader.into_inner().is_seekable());
    assert_eq!(decode(&input, Some("audio/webm"))?.len(), 640);
    Ok(())
}

#[test]
fn live_webm_counts_laced_frames_and_rejects_incomplete_groups() -> Result<()> {
    let mut input = webm(true, true);
    input.truncate(input.len() - 20);
    // Two fixed-sized laced frames, with a total duration of 40 ms.
    let block = element(
        0xa1,
        &[0x81, 0, 0, 4, 1, 0xf8, 0xff, 0xfe, 0xf8, 0xff, 0xfe],
    );
    let base = input.len();
    input.extend(element(
        0xa0,
        &[block.clone(), element(0x9b, &[40])].concat(),
    ));
    assert_eq!(decode(&input, Some("audio/webm"))?.len(), 640);
    input.truncate(base);
    input.extend(element(0xa0, &block.repeat(2)));
    assert!(decode(&input, None).is_err());
    input.truncate(base);
    input.extend(element(0xa0, &block[..block.len() - 1]));
    assert!(decode(&input, None).is_err());
    Ok(())
}

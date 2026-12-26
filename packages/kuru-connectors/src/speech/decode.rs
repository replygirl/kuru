//! Normalize one explicit voice attachment. Leave delivery, authorization
//! and choice of recognizer to the caller. No output files or subprocesses.
mod framing;
mod webm;

use super::{MAX_SAMPLES, SAMPLE_RATE};
use anyhow::{Context, Result, ensure};
use std::io::Cursor;
use symphonia::{
    core::{
        codecs::registry::CodecRegistry,
        common::Limit,
        errors::Error as DecodeError,
        formats::{
            FormatReader,
            probe::{Hint, Probe},
            well_known::*,
        },
        io::{MediaSourceStream, ReadOnlySource},
        meta::MetadataOptions,
    },
    default::{formats::IsoMp4Reader, get_probe, register_enabled_codecs},
};
use symphonia_opus::OpusDecoder;

pub const MAX_ATTACHMENT_BYTES: usize = 8 * 1024 * 1024;
const MAX_PACKET_FRAMES: usize = 16384;
const MAX_PACKETS: usize = 1 << 17;

/// Run on a blocking worker. Only the normalized samples may go to the
/// selected recognizer. Container metadata and codec errors stay private.
pub fn decode(bytes: &[u8], mime_hint: Option<&str>) -> Result<Vec<i16>> {
    ensure!(
        bytes.len() <= MAX_ATTACHMENT_BYTES,
        "voice attachment exceeds 8 MiB"
    );
    normalize(bytes, mime_hint).map_err(|_| {
        anyhow::anyhow!(
            "Cannot read this voice message. Send a shorter recording or type a message"
        )
    })
}

fn probe(bytes: &[u8]) -> Result<Box<dyn FormatReader + '_>> {
    let metadata = MetadataOptions::default()
        .limit_tag_bytes(Limit::Maximum(0))
        .limit_visual_bytes(Limit::Maximum(0));
    if bytes.get(4..8) == Some(b"ftyp") {
        // MP4 may put its sample table after the data. Only that reader
        // gets a seekable source, even when another marker follows.
        let mut mp4 = Probe::new();
        mp4.register_format::<IsoMp4Reader<'_>>();
        let stream = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
        return Ok(mp4.probe(&Hint::new(), stream, Default::default(), metadata)?);
    }
    // A forward-only source keeps WebM from following repeated SeekHead
    // references and MP3 from trimming audio against an estimated duration.
    let stream = MediaSourceStream::new(Box::new(ReadOnlySource::new(bytes)), Default::default());
    Ok(get_probe().probe(&Hint::new(), stream, Default::default(), metadata)?)
}

fn normalize(bytes: &[u8], hint: Option<&str>) -> Result<Vec<i16>> {
    let ogg = bytes.starts_with(b"OggS");
    if ogg {
        framing::ogg(bytes)?;
    }
    let webm_packets = bytes
        .starts_with(&0x1a45_dfa3u32.to_be_bytes())
        .then(|| webm::packets(bytes))
        .transpose()?;
    let mut format = probe(bytes)?;
    let mut mpeg = None;
    let mime = match format.format_info().format {
        FORMAT_ID_WAVE => {
            let length: [u8; 4] = bytes.get(4..8).context("short WAV")?.try_into()?;
            ensure!(
                bytes.starts_with(b"RIFF")
                    && u32::from_le_bytes(length) as usize == bytes.len() - 8,
                "invalid RIFF length"
            );
            "audio/wav"
        }
        FORMAT_ID_OGG if ogg => "audio/ogg",
        FORMAT_ID_MKV if webm_packets.is_some() => "audio/webm",
        FORMAT_ID_MP3 => "audio/mpeg",
        FORMAT_ID_ISOMP4 => "audio/mp4",
        _ => anyhow::bail!("unsupported container"),
    };
    ensure!(
        hint.is_none_or(|value| value == mime),
        "unexpected container"
    );
    let [track] = format.tracks() else {
        anyhow::bail!("expected one audio track")
    };
    let id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .context("missing audio codec")?;
    ensure!(
        params
            .channels
            .as_ref()
            .is_none_or(|c| matches!(c.count(), 1 | 2))
            && params
                .sample_rate
                .is_none_or(|r| (8_000..=48_000).contains(&r))
            && params
                .max_frames_per_packet
                .is_none_or(|n| n <= MAX_PACKET_FRAMES as u64)
            && params
                .extra_data
                .as_ref()
                .is_none_or(|data| data.len() <= 64 * 1024),
        "outside voice limits"
    );
    let mut codecs = CodecRegistry::new();
    register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder::<OpusDecoder>();
    let mut decoder = codecs.make_audio_decoder(params, &Default::default())?;
    let mut temp = Vec::<i16>::new();
    let mut output = Mono::default();
    let mut packets = 0;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            // Streaming EBML can finish by reading the next header at EOF.
            // Require complete element boundaries and every declared packet.
            Err(DecodeError::IoError(error))
                if error.kind() == std::io::ErrorKind::UnexpectedEof
                    && webm_packets == Some(packets) =>
            {
                break;
            }
            Err(error) => return Err(error.into()),
        };
        packets += 1;
        ensure!(
            packets <= MAX_PACKETS && packet.track_id == id && packet.data.len() <= 512 * 1024,
            "unexpected packet"
        );
        if mime == "audio/mpeg" {
            let remaining = match mpeg {
                None => framing::mpeg_audio(bytes, &packet.data)?,
                Some(data) => data,
            };
            mpeg = Some(
                remaining
                    .strip_prefix(packet.data.as_ref())
                    .context("MPEG frame gap")?,
            );
        }
        let block = decoder.decode(&packet)?;
        let spec = block.spec();
        let channels = spec.channels().count();
        ensure!(
            block.frames() <= MAX_PACKET_FRAMES && matches!(channels, 1 | 2),
            "outside voice limits"
        );
        temp.resize(block.samples_interleaved(), 0);
        block.copy_to_slice_interleaved(&mut temp);
        output.push(spec.rate(), channels, &temp)?;
    }
    ensure!(
        webm_packets.is_none_or(|expected| expected == packets),
        "missing WebM packet"
    );
    if let Some(tail) = mpeg {
        ensure!(
            tail.is_empty() || (tail.len() == 128 && tail.starts_with(b"TAG")),
            "partial MPEG frame"
        );
    }
    output.finish()
}

// Integrate each input frame over the corresponding 16 kHz intervals.
// The remainder crosses packet boundaries. Integer weights avoid time drift
// at fractional ratios such as 44.1 kHz and preserve 16 kHz mono exactly.
#[derive(Default)]
struct Mono {
    source: Option<(u32, usize)>,
    weight: u32,
    sum: i64,
    samples: Vec<i16>,
}

impl Mono {
    fn push(&mut self, rate: u32, channels: usize, block: &[i16]) -> Result<()> {
        ensure!(
            (8_000..=48_000).contains(&rate) && matches!(channels, 1 | 2),
            "invalid format"
        );
        ensure!(
            *self.source.get_or_insert((rate, channels)) == (rate, channels),
            "changing format"
        );
        for frame in block.chunks_exact(channels) {
            let mono = frame.iter().map(|&s| i64::from(s)).sum::<i64>() / channels as i64;
            let mut remaining = SAMPLE_RATE as u32;
            while remaining > 0 {
                let width = remaining.min(rate - self.weight);
                self.sum += mono * i64::from(width);
                self.weight += width;
                remaining -= width;
                if self.weight == rate {
                    self.flush()?;
                }
            }
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        ensure!(self.samples.len() < MAX_SAMPLES, "recording too long");
        self.samples
            .push((self.sum / i64::from(self.weight)) as i16);
        self.weight = 0;
        self.sum = 0;
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<i16>> {
        if self.weight > 0 {
            self.flush()?;
        }
        ensure!(!self.samples.is_empty(), "empty recording");
        Ok(self.samples)
    }
}

#[cfg(test)]
mod tests;

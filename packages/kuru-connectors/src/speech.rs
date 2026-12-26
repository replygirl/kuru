//! Bounded speech processing with local English recognition and synthesis.
//! The caller owns devices, visibility, source selection and cancellation.
//! Run CPU work on a blocking worker.
mod decode;
pub use decode::{MAX_ATTACHMENT_BYTES, decode};

use anyhow::{Result, bail, ensure};
use flite_rs::Flow;
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use roest_whisper::{
    AudioContext, BeamWidth, Cancel, ContextLength, Engine, EngineOptions, Language, Positions,
    PreparedOptions, TemperatureLadder, TranscribeOptions,
};
use sha2::{Digest, Sha256};
use std::{io::Write, num::NonZeroUsize};
use uuid::Uuid;

/// Signed 16-bit mono PCM. A capture ends at this byte bound even when
/// the user has not explicitly stopped it. Silence never triggers a send.
pub const SAMPLE_RATE: usize = roest_whisper::SAMPLE_RATE;
pub const MAX_SAMPLES: usize = 4 * 1024 * 1024;
pub const MAX_PASSAGE_BYTES: usize = 1024;
const WAV_HEADER_BYTES: usize = 44;
const MAX_TRANSCRIPT_BYTES: usize = 64 * 1024;
const MODEL_BYTES: usize = 29_889_227;
const MODEL_DIGEST: [u8; 32] = [
    0x3d, 0x11, 0x80, 0x6c, 0x1f, 0xec, 0x19, 0x22, 0x6f, 0x21, 0x0c, 0x52, 0x86, 0xf5, 0x8e, 0xf8,
    0xc0, 0xe8, 0x83, 0xc8, 0xb1, 0xf6, 0xa8, 0xa9, 0xc6, 0x95, 0xc3, 0xb1, 0xfe, 0xe3, 0x5c, 0xe8,
];

/// Required notices for the processors and bundled data.
pub const NOTICES: &str = include_str!("../SPEECH-LICENSES.txt");

pub struct Recognizer {
    engine: Engine,
    settings: PreparedOptions,
}

fn interrupted(cancelled: &dyn Fn() -> bool) -> Result<()> {
    ensure!(!cancelled(), "speech cancelled");
    Ok(())
}

fn model_unavailable<T>(_: T) -> anyhow::Error {
    anyhow::anyhow!("local speech model unavailable. Check the installation or type a message")
}

fn check_recording(samples: &[i16]) -> Result<()> {
    ensure!(samples.len() <= MAX_SAMPLES, "recording exceeds 8 MiB");
    ensure!(
        samples.iter().any(|&sample| sample != 0),
        "no speech recorded. Check microphone access or type a message"
    );
    Ok(())
}

/// Serialize 16 kHz, signed mono PCM with no metadata or original file name.
pub fn wav(samples: &[i16]) -> Result<Vec<u8>> {
    check_recording(samples)?;
    let size = u32::try_from(std::mem::size_of_val(samples))?;
    let rate = SAMPLE_RATE as u32;
    let mut bytes = Vec::with_capacity(WAV_HEADER_BYTES + size as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // one channel
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(bytes)
}

impl Recognizer {
    /// Only the fixed public weights cross the engine's file-only API. Keep the
    /// private directory and the written file open through loading and remove
    /// that exact tree before returning. No microphone data reaches disk.
    pub fn load(model: &[u8]) -> Result<Self> {
        if model.len() != MODEL_BYTES || Sha256::digest(model).as_slice() != MODEL_DIGEST {
            return Err(model_unavailable(()));
        }
        let temp = std::env::temp_dir()
            .canonicalize()
            .map_err(model_unavailable)?;
        let parent = Directory::open(&temp, Privacy::Inherited, NameRetention::Pinned)
            .map_err(model_unavailable)?;
        let dir = parent
            .create_private_directory(format!("kuru-speech-{}", Uuid::new_v4()).as_ref())
            .map_err(model_unavailable)?;
        let result = load_private(model, &dir);
        dir.remove_tree().map_err(model_unavailable)?;
        result
    }

    /// Return text for an editable draft. This never submits a turn.
    pub fn transcribe(&self, samples: &[i16], cancelled: &dyn Fn() -> bool) -> Result<String> {
        interrupted(cancelled)?;
        check_recording(samples)?;
        // Keep clipped word boundaries away from the window edges. These
        // margins are added after capture stops, never by waiting for silence.
        let leading = SAMPLE_RATE / 4;
        let mut audio = vec![0.0; leading + samples.len() + SAMPLE_RATE / 2];
        for (out, &input) in audio[leading..].iter_mut().zip(samples) {
            *out = f32::from(input) / 32768.0;
        }
        let report = self
            .engine
            .transcribe(&audio, &self.settings, Cancel::when(cancelled));
        interrupted(cancelled)?;
        let text = match report {
            Ok(report) => report.transcript.text(),
            Err(roest_whisper::Error::Cancelled) => bail!("speech cancelled"),
            Err(_) => bail!("could not transcribe locally. Try again or type a message"),
        };
        checked_transcript(&text, samples.len())
    }
}

pub(crate) fn checked_transcript(text: &str, samples: usize) -> Result<String> {
    let text = text.trim();
    // Very short or noisy clips can cause the decoder to repeat a phrase.
    // Recheck its speech rate against the actual recording, excluding padding.
    ensure!(
        text.len() <= MAX_TRANSCRIPT_BYTES
            && text.chars().any(char::is_alphanumeric)
            && !text.chars().any(char::is_control)
            && roest_whisper::transcript::fits_speech_rate(text, samples.max(SAMPLE_RATE)),
        "no usable transcript. Try again or type a message"
    );
    Ok(text.to_owned())
}

fn load_private(model: &[u8], dir: &Directory) -> Result<Recognizer> {
    let name = "model.bin".as_ref();
    let mut file = dir.create_new(name).map_err(model_unavailable)?;
    file.write_all(model).map_err(model_unavailable)?;
    dir.verify(name, &file).map_err(model_unavailable)?;
    let options = EngineOptions {
        threads: NonZeroUsize::new(
            std::thread::available_parallelism()
                .map_or(1, NonZeroUsize::get)
                .min(4),
        ),
        ..Default::default()
    };
    let engine = Engine::load(&dir.path().join(name), &options).map_err(model_unavailable)?;
    dir.verify(name, &file).map_err(model_unavailable)?;
    let settings = engine
        .prepare_options(TranscribeOptions {
            // 50 encoder positions per second. Leave two seconds of context
            // and an eight-second floor for short words without encoding the
            // full thirty seconds for every dictation.
            audio_context: AudioContext::Fit {
                margin: Positions::new(100),
                minimum: Some(ContextLength::try_from(400usize).map_err(model_unavailable)?),
            },
            beam: BeamWidth::try_from(3).map_err(model_unavailable)?,
            suppress_non_speech: true,
            fallback: TemperatureLadder::OFF,
            ..TranscribeOptions::new(Language::ENGLISH)
        })
        .map_err(model_unavailable)?;
    Ok(Recognizer { engine, settings })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Kal,
    Slt,
}

/// Break at whitespace when possible. Even an unbroken URL makes progress
/// without exceeding the synthesizer's byte budget or splitting a codepoint.
pub fn passages(mut text: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        text = text.trim_start();
        if text.is_empty() {
            return None;
        }
        let mut end = text.floor_char_boundary(MAX_PASSAGE_BYTES.min(text.len()));
        if end < text.len()
            && let Some(at) = text[..end].rfind(char::is_whitespace)
        {
            end = at;
        }
        let (passage, rest) = text.split_at(end);
        text = rest;
        Some(passage)
    })
}

fn attachment_audio(chunks: impl Iterator<Item = Result<Vec<i16>>>) -> Result<Vec<u8>> {
    const CAPACITY: usize = (MAX_ATTACHMENT_BYTES - WAV_HEADER_BYTES) / size_of::<i16>();
    let mut recording = Vec::new();
    for chunk in chunks {
        let samples = chunk?;
        ensure!(
            samples.len() <= CAPACITY - recording.len(),
            "spoken reply exceeds the attachment limit"
        );
        recording.extend(samples);
    }
    wav(&recording)
}

pub struct Synthesizer(flite_rs::Engine);

impl Synthesizer {
    pub fn load() -> Result<Self> {
        flite_rs::Engine::try_new()
            .map(Self)
            .map_err(|_| anyhow::anyhow!("local voices unavailable. Check the installation"))
    }

    /// Render the whole public reply for a single upload. An interrupted or
    /// oversized reply must never be sent as a partial recording.
    pub fn attachment(
        &mut self,
        voice: Voice,
        text: &str,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>> {
        interrupted(cancelled)?;
        ensure!(text.len() <= MAX_TRANSCRIPT_BYTES, "spoken reply too long");
        let bytes =
            attachment_audio(passages(text).map(|part| self.speak(voice, part, cancelled)))?;
        interrupted(cancelled)?;
        Ok(bytes)
    }

    /// Synthesize one bounded passage into the same format as capture.
    /// Callers can stop between periods even within a long sentence.
    pub fn speak(
        &mut self,
        voice: Voice,
        text: &str,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<i16>> {
        interrupted(cancelled)?;
        ensure!(
            text.len() <= MAX_PASSAGE_BYTES && !text.trim().is_empty(),
            "expected a short nonempty speech passage"
        );
        let name = match voice {
            Voice::Kal => "kal",
            Voice::Slt => "slt",
        };
        ensure!(self.0.select_voice(name), "local voice unavailable");
        let repeats = match self.0.sample_rate() {
            8_000 => 2,
            16_000 => 1,
            _ => bail!("unsupported local voice rate"),
        };
        let mut audio = Vec::new();
        let mut stopped = None;
        self.0.synthesize_streaming(text, |period| {
            if cancelled() {
                stopped = Some("speech cancelled");
                return Flow::Stop;
            }
            if period.len() > (MAX_SAMPLES - audio.len()) / repeats {
                stopped = Some("speech exceeds the playback buffer");
                return Flow::Stop;
            }
            if repeats == 1 {
                audio.extend_from_slice(period);
            } else {
                for &sample in period {
                    audio.extend_from_slice(&[sample, sample]);
                }
            }
            Flow::Continue
        });
        if let Some(reason) = stopped {
            bail!(reason);
        }
        interrupted(cancelled)?;
        ensure!(!audio.is_empty(), "no pronounceable words in this passage");
        Ok(audio)
    }
}

#[cfg(test)]
mod tests;

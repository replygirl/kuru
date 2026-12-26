//! The terminal owns exactly one device or speech operation at a time.
//! Hardware lives on its blocking worker until that worker reports completion.
use super::{Report, Route, Speech};
use anyhow::{Result, ensure};
use kuru_connectors::speech::{Recognizer, Synthesizer, passages};
use kuru_platform::audio::{Capture, Playback};
use kuru_runtime::CancellationToken;
use std::time::Duration;
use tokio::task::{JoinHandle, spawn_blocking};

const POLL: Duration = Duration::from_millis(16);
pub(super) type Job = JoinHandle<Result<Report>>;

fn check(cancel: &CancellationToken) -> Result<()> {
    ensure!(!cancel.is_cancelled(), "Voice cancelled");
    Ok(())
}

pub(super) fn capture(cancel: CancellationToken, stop: CancellationToken) -> Job {
    spawn_blocking(move || {
        check(&cancel)?;
        #[cfg(feature = "test-support")]
        if let Some(device) = fixture() {
            use kuru_platform::audio::DeviceError;
            match device.as_str() {
                "denied" => return Err(DeviceError::AccessDenied.into()),
                "missing" => return Err(DeviceError::Unavailable.into()),
                _ => {
                    while !stop.is_cancelled() {
                        check(&cancel)?;
                        std::thread::sleep(POLL);
                    }
                    return Ok(Report::Recorded(vec![0; 16_000]));
                }
            }
        }
        let mut mic = Capture::start()?;
        loop {
            check(&cancel)?;
            if stop.is_cancelled() || mic.full()? {
                return Ok(Report::Recorded(mic.finish()?));
            }
            std::thread::sleep(POLL);
        }
    })
}

pub(super) fn transcribe(cancel: CancellationToken, route: Route, audio: Vec<i16>) -> Job {
    match route {
        Route::Local => spawn_blocking(move || {
            check(&cancel)?;
            #[cfg(feature = "test-support")]
            if fixture().is_some() {
                return Ok(Report::Draft("yes".to_owned()));
            }
            let model = Recognizer::load(crate::cli::SPEECH_MODEL)?;
            model
                .transcribe(&audio, &|| cancel.is_cancelled())
                .map(Report::Draft)
        }),
        Route::ChatGpt(provider, binding) => tokio::spawn(async move {
            tokio::select! {
                biased;
                () = cancel.cancelled() => anyhow::bail!("Voice cancelled"),
                result = provider.transcribe(binding, &audio) => result.map(Report::Draft),
            }
        }),
    }
}

pub(super) fn play(cancel: CancellationToken, speech: Speech) -> Job {
    spawn_blocking(move || {
        check(&cancel)?;
        #[cfg(feature = "test-support")]
        if fixture().is_some() {
            while !cancel.is_cancelled() {
                std::thread::sleep(POLL);
            }
            return Ok(Report::Played);
        }
        let mut engine = Synthesizer::load()?;
        for text in passages(&speech.text) {
            let samples = engine.speak(speech.voice, text, &|| cancel.is_cancelled())?;
            check(&cancel)?;
            let mut device = Playback::start(samples)?;
            while !device.finished()? {
                check(&cancel)?;
                std::thread::sleep(POLL);
            }
        }
        Ok(Report::Played)
    })
}

// Test executables accept only fixed, device-free scenarios. There is no
// file read, configurable transcript, destination, or change to live builds.
#[cfg(feature = "test-support")]
fn fixture() -> Option<String> {
    std::env::var("KURU_TEST_VOICE")
        .ok()
        .filter(|v| matches!(v.as_str(), "denied" | "missing" | "draft"))
}

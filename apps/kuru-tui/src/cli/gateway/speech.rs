//! Audio stays at the edge. Only text enters the conversation or permission system.
use super::{Address, GatewayCommand, Service, Target, runner::Runner, store::State};
use anyhow::Result;
use clap::ValueEnum;
use kuru_connectors::speech::{self, MAX_ATTACHMENT_BYTES, Recognizer, Synthesizer, Voice};
use kuru_gateway::{Attachment, SendOutcome};
use kuru_runtime::control::channel::Reply;
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum VoiceMode {
    /// Transcribe incoming English recordings with the bundled model.
    Input,
    /// Also send a local reading of each new public reply after the text.
    Both,
}

impl VoiceMode {
    pub(super) fn notice(self) -> &'static str {
        match self {
            Self::Input => {
                "Voice input uses local English transcription. Kuru keeps the text. Type approval decisions."
            }
            Self::Both => {
                "Voice uses local English transcription and local speech synthesis. Kuru keeps the text and sends spoken replies here. Type approval decisions."
            }
        }
    }

    pub(super) fn reading(self, reply: &Reply) -> Option<(Voice, String)> {
        if !matches!(self, Self::Both)
            || reply.reused
            || reply.truncated
            || reply.text.trim().is_empty()
        {
            return None;
        }
        let number = reply.speaker_number?;
        let voice = if number.is_multiple_of(2) {
            Voice::Slt
        } else {
            Voice::Kal
        };
        Some((voice, format!("Speaker {number}. {}", reply.text)))
    }
}

impl Service {
    pub(super) fn voice(&self) -> Option<VoiceMode> {
        match &self.cli.command {
            Some(crate::cli::Command::Gateway {
                command: GatewayCommand::Run { voice, .. },
            }) => *voice,
            _ => None,
        }
    }

    pub(super) fn notice(&self, address: &Address) -> String {
        let mut message = address.notice();
        if let Some(mode) = self.voice() {
            message.push(' ');
            message.push_str(mode.notice());
        }
        message
    }
}

impl Runner<'_> {
    /// Called only after authorization and disclosure. The caption is never an
    /// alternative prompt and the resulting text never passes through command parsing.
    pub(super) async fn transcribe(
        &self,
        file: Attachment,
    ) -> std::result::Result<String, &'static str> {
        self.service
            .voice()
            .ok_or("Voice input is unavailable. Please send text.")?;
        let stop = self.service.stop.clone();
        let failed = "Cannot read this voice message. Send a shorter recording up to 8 MiB or type a message.";
        let bytes = tokio::select! {
            biased;
            () = stop.cancelled() => return Err("Gateway stopped."),
            result = self.bot.fetch(&file, MAX_ATTACHMENT_BYTES) => result.map_err(|_| failed)?,
        };
        tokio::task::spawn_blocking(move || {
            if stop.is_cancelled() {
                return Err("Gateway stopped.");
            }
            let samples =
                Zeroizing::new(speech::decode(&bytes, file.mime_hint()).map_err(|_| failed)?);
            drop(bytes);
            let model = Recognizer::load(crate::cli::SPEECH_MODEL)
                .map_err(|_| "Local transcription is unavailable. Please send text.")?;
            model
                .transcribe(&samples, &|| stop.is_cancelled())
                .map_err(|_| failed)
        })
        .await
        .map_err(|_| failed)?
    }

    /// Text has already been delivered. Never retry an ambiguous upload.
    pub(super) async fn speak(
        &self,
        target: &Target,
        (voice, text): (Voice, String),
    ) -> Result<State> {
        self.service.check(target).await?;
        let stop = self.service.stop.clone();
        let Ok(Ok(bytes)) = tokio::task::spawn_blocking(move || {
            Synthesizer::load()?.attachment(voice, &text, &|| stop.is_cancelled())
        })
        .await
        else {
            return Ok(State::Failed);
        };
        self.service.check(target).await?;
        let outcome = tokio::select! {
            biased;
            () = self.service.stop.cancelled() => return Ok(State::Uncertain),
            result = self.bot.send_audio(&target.address, &bytes) => result,
        };
        Ok(match outcome {
            SendOutcome::Sent => State::Connected,
            SendOutcome::Uncertain => State::Uncertain,
            SendOutcome::Rejected => State::Failed,
            SendOutcome::RateLimited(_) => State::Throttled,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_identify_fresh_public_speakers_and_skip_repeats_or_partial_answers() {
        let mut reply = Reply {
            text: "Take the train.".into(),
            truncated: false,
            reused: false,
            speaker_number: Some(1),
            permission_required: false,
            denied: false,
        };
        assert!(VoiceMode::Input.reading(&reply).is_none());
        let read = |reply: &Reply| VoiceMode::Both.reading(reply);
        assert_eq!(
            read(&reply),
            Some((Voice::Kal, "Speaker 1. Take the train.".into()))
        );
        reply.speaker_number = Some(2);
        assert_eq!(
            read(&reply),
            Some((Voice::Slt, "Speaker 2. Take the train.".into()))
        );
        reply.reused = true;
        assert!(read(&reply).is_none());
        reply.reused = false;
        reply.truncated = true;
        assert!(read(&reply).is_none());
        reply.truncated = false;
        reply.speaker_number = None;
        assert!(read(&reply).is_none());
        reply.speaker_number = Some(1);
        reply.text.clear();
        assert!(read(&reply).is_none());
    }
}

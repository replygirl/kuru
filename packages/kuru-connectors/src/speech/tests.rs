use super::*;
use std::cell::Cell;

#[test]
fn passages_are_nonempty_bounded_and_lossless_across_character_boundaries() {
    let text = format!(
        "Alice.  Hello 👋\n{} 世界",
        "🎙".repeat(2 * MAX_PASSAGE_BYTES)
    );
    let pieces: Vec<_> = passages(&text).collect();
    assert!(
        pieces
            .iter()
            .all(|p| (1..=MAX_PASSAGE_BYTES).contains(&p.len()))
    );
    let compact = |s: &str| s.split_whitespace().collect::<String>();
    assert_eq!(compact(&pieces.concat()), compact(&text));
    assert_eq!(passages("  \n ").count(), 0);
}

#[test]
fn one_complete_recording_covers_every_passage_or_returns_an_error() -> Result<()> {
    let mut synth = Synthesizer::load()?;
    let text = format!(
        "The first sentence.{}The last sentence.",
        " ".repeat(MAX_PASSAGE_BYTES)
    );
    let bytes = synth.attachment(Voice::Slt, &text, &|| false)?;
    let first = synth.speak(Voice::Slt, "The first sentence.", &|| false)?;
    let last = synth.speak(Voice::Slt, "The last sentence.", &|| false)?;
    let actual = decode(&bytes, Some("audio/wav"))?;
    assert_eq!(actual.len(), first.len() + last.len());
    assert!(actual.starts_with(&first));
    assert!(actual.ends_with(&last));
    for invalid in ["  ", &"z".repeat(MAX_TRANSCRIPT_BYTES + 1)] {
        assert!(synth.attachment(Voice::Slt, invalid, &|| false).is_err());
    }
    let calls = Cell::new(0);
    let stop = || {
        calls.set(calls.get() + 1);
        calls.get() == 5
    };
    let error = synth.attachment(Voice::Slt, &text, &stop).unwrap_err();
    assert_eq!(error.to_string(), "speech cancelled");
    Ok(())
}

#[test]
fn attachment_limit_includes_the_wave_header_and_every_chunk() -> Result<()> {
    let capacity = (MAX_ATTACHMENT_BYTES - WAV_HEADER_BYTES) / size_of::<i16>();
    let chunks = |extra| [Ok(vec![1; capacity - 1]), Ok(vec![2; extra])].into_iter();
    assert_eq!(attachment_audio(chunks(1))?.len(), MAX_ATTACHMENT_BYTES);
    assert!(attachment_audio(chunks(2)).is_err());
    assert!(attachment_audio([Ok(vec![0; 20])].into_iter()).is_err());
    Ok(())
}

#[test]
fn two_voices_speak_the_same_public_passage_and_observe_cancellation() -> Result<()> {
    let mut synth = Synthesizer::load()?;
    let text = "The local test is ready.";
    let first = synth.speak(Voice::Kal, text, &|| false)?;
    let second = synth.speak(Voice::Slt, text, &|| false)?;
    assert_ne!(first, second);
    for result in [first, second] {
        assert!((SAMPLE_RATE / 4..MAX_SAMPLES).contains(&result.len()));
        assert!(result.iter().any(|x| *x != 0));
    }
    for invalid in [" ", &"z".repeat(MAX_PASSAGE_BYTES + 1)] {
        assert!(synth.speak(Voice::Kal, invalid, &|| false).is_err());
    }
    let calls = Cell::new(0);
    let stop = || {
        calls.set(calls.get() + 1);
        calls.get() == 3
    };
    let error = synth.speak(Voice::Slt, text, &stop).unwrap_err();
    assert_eq!(error.to_string(), "speech cancelled");
    assert_eq!(calls.get(), 3);
    Ok(())
}

#[test]
fn recognition_fails_closed_on_unusable_input() {
    assert!(check_recording(&[]).is_err());
    assert!(check_recording(&[0; 512]).is_err());
    assert!(check_recording(&vec![1; MAX_SAMPLES + 1]).is_err());
    assert!(check_recording(&vec![1; MAX_SAMPLES]).is_ok());
    assert!(Recognizer::load(b"incorrect").is_err());
    assert!(Recognizer::load(&vec![0; MODEL_BYTES]).is_err());
    assert!(NOTICES.contains("Carnegie Mellon"));
    assert!(NOTICES.contains("roest-whisper"));
    assert!(NOTICES.contains("ggml-tiny.en-q5_0.bin"));
}

#[test]
fn short_clips_reject_impossible_repetitions_and_controls() {
    assert_eq!(
        checked_transcript(" Stop. ", SAMPLE_RATE / 2).unwrap(),
        "Stop."
    );
    for text in [
        "",
        "...",
        "a\x1bb",
        &"Save this for later. ".repeat(6),
        &"x".repeat(MAX_TRANSCRIPT_BYTES + 1),
    ] {
        assert!(checked_transcript(text, SAMPLE_RATE).is_err());
    }
}

#[test]
#[ignore = "explicit local recognition weights supplied by the build-input proof"]
fn transcribe_a_real_offline_phrase() -> Result<()> {
    let path = std::env::var_os("KURU_TEST_SPEECH_MODEL")
        .ok_or_else(|| anyhow::anyhow!("supply the pinned GGML model file"))?;
    let recognizer = Recognizer::load(&std::fs::read(path)?)?;
    let mut synth = Synthesizer::load()?;
    let audio = synth.speak(
        Voice::Slt,
        "The quick brown fox jumps over the lazy dog.",
        &|| false,
    )?;
    let calls = Cell::new(0);
    let error = recognizer
        .transcribe(&audio, &|| {
            calls.set(calls.get() + 1);
            calls.get() >= 3
        })
        .unwrap_err();
    assert_eq!(error.to_string(), "speech cancelled");
    let text = recognizer.transcribe(&audio, &|| false)?;
    let words = text.to_lowercase();
    assert!(
        words.contains("brown fox") && words.contains("dog"),
        "{text:?}"
    );
    for voice in [Voice::Kal, Voice::Slt] {
        let clip = synth.speak(voice, "Save this for later.", &|| false)?;
        let draft = recognizer.transcribe(&clip, &|| false)?.to_lowercase();
        assert_eq!(draft.matches("save this for later").count(), 1, "{draft:?}");
    }
    Ok(())
}

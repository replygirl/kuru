use super::*;
use std::cell::Cell;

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

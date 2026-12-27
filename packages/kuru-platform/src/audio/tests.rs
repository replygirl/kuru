use super::*;

#[test]
fn real_callbacks_finish_stop_and_reopen_without_a_system_device() -> Result<(), DeviceError> {
    const TEST: &[Backend] = &[Backend::Null];
    let mut input = Capture::open(TEST, 641)?;
    await_device(|| input.full())?;
    let recording = input.finish()?;
    assert_eq!(recording, vec![0; 641]);
    let mut output = Playback::open(TEST, recording)?;
    await_device(|| output.finished())?;
    drop(output);

    // A cancelled stream releases its device even with data left.
    drop(Playback::open(TEST, vec![400; 10 * SAMPLE_RATE])?);
    drop(Capture::open(TEST, SAMPLE_RATE)?);
    let mut reopened = Capture::open(TEST, 7)?;
    await_device(|| reopened.full())?;
    assert_eq!(reopened.finish()?, vec![0; 7]);
    Ok(())
}

fn await_device(mut done: impl FnMut() -> Result<bool, DeviceError>) -> Result<(), DeviceError> {
    let started = Instant::now();
    while !done()? {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "null device did not finish"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

#[test]
fn irregular_frames_preserve_capture_order_and_drain_to_silence() {
    let mut samples = Vec::with_capacity(5);
    record(&mut samples, &[1, -1], 5);
    record(&mut samples, &[], 5);
    record(&mut samples, &[3, 4, -5, 6], 5);
    record(&mut samples, &[7], 5);
    assert_eq!(samples, [1, -1, 3, 4, -5]);
    let mut out = [9; 3];
    let cursor = render(&samples, 0, &mut out);
    assert_eq!(out, [1, -1, 3]);
    let cursor = render(&samples, cursor, &mut out);
    assert_eq!(out, [4, -5, 0]);
    assert_eq!(render(&samples, cursor, &mut out), 9);
    assert_eq!(out, [0; 3]);
    let end = samples.len() + TAIL;
    assert_eq!(render(&samples, end, &mut out), end);
}

#[test]
fn stalls_and_loss_are_distinct_from_ongoing_silent_input() {
    let start = Instant::now();
    let mut progress = Progress {
        observed: 0,
        moved_at: start,
        end: 4,
    };
    assert_eq!(progress.check(true, 0, start), Ok(false));
    for n in 1..4 {
        assert_eq!(
            progress.check(true, n, start + NO_PROGRESS * n as u32),
            Ok(false)
        );
    }
    assert_eq!(
        progress.check(true, 3, start + NO_PROGRESS * 4),
        Err(DeviceError::Interrupted)
    );
    assert_eq!(
        progress.check(false, 4, start),
        Err(DeviceError::Interrupted)
    );
}

#[test]
fn missing_devices_and_denied_access_do_not_open_a_fallback() {
    assert!(!system_backends().contains(&Backend::Null));
    assert!(matches!(context(&[]), Err(DeviceError::Unavailable)));
    assert_eq!(
        DeviceError::from_native(ffi::ma_result_MA_ACCESS_DENIED),
        DeviceError::AccessDenied
    );
    assert_eq!(
        DeviceError::from_native(ffi::ma_result_MA_DEVICE_NOT_STARTED),
        DeviceError::Interrupted
    );
    assert_eq!(
        DeviceError::from_native(ffi::ma_result_MA_NO_DEVICE),
        DeviceError::Unavailable
    );
    let opaque = DeviceError::from(MaudioError::other("private device"));
    assert_eq!(opaque, DeviceError::Unavailable);
    assert!(!opaque.to_string().contains("private device"));
    for error in [
        DeviceError::AccessDenied,
        DeviceError::Interrupted,
        DeviceError::Unavailable,
    ] {
        assert!(error.to_string().contains("typing"));
    }
    for bad in [Vec::new(), vec![0; MAX_SAMPLES + 1]] {
        assert!(matches!(
            Playback::start(bad),
            Err(DeviceError::InvalidLength)
        ));
    }
    assert!(DeviceError::InvalidLength.to_string().contains("8 MiB"));
    assert!(NOTICES.contains("David Reid"));
}

#[test]
fn failed_capture_init_releases_the_reserved_pcm() -> Result<(), DeviceError> {
    let context = context(&[Backend::Null])?;
    let samples = Buffer::new(Mutex::new(Vec::with_capacity(MAX_SAMPLES)));
    let probe = Arc::downgrade(&samples);
    let result = DeviceBuilder::capture()
        .i16()
        .context(&context)
        .sample_rate(SampleRate::Sr16000)
        .capture_channels(ffi::MA_MAX_CHANNELS + 1)
        .with_callback(samples.capture(MAX_SAMPLES));
    assert!(matches!(result, Err(e) if e.ma_result() == ffi::ma_result_MA_INVALID_ARGS));
    drop(samples);
    assert!(probe.upgrade().is_none());
    Ok(())
}

#[test]
fn failed_playback_init_releases_the_recording() -> Result<(), DeviceError> {
    let context = context(&[Backend::Null])?;
    let samples = Buffer::new(vec![42; SAMPLE_RATE]);
    let probe = Arc::downgrade(&samples);
    let result = DeviceBuilder::playback()
        .i16()
        .context(&context)
        .sample_rate(SampleRate::Sr16000)
        .playback_channels(ffi::MA_MAX_CHANNELS + 1)
        .with_callback(samples.playback());
    assert!(matches!(result, Err(e) if e.ma_result() == ffi::ma_result_MA_INVALID_ARGS));
    drop(samples);
    assert!(probe.upgrade().is_none());
    Ok(())
}

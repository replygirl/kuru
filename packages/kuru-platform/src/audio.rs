//! Owned mono speech streams. Acquire and drop on a blocking worker.
//! Poll while active and drop immediately on cancellation or device failure.
//! Only the device callback touches the audio buffer while a stream is open.
use maudio::{
    MaudioError,
    audio::sample_rate::SampleRate,
    backend::Backend,
    context::{Context, ContextBuilder},
    device::{
        CallBackDevice, Device, DeviceOps,
        device_builder::{DeviceBuilder, DeviceBuilderOps},
    },
    maudio_sys::ffi,
};
use std::{
    fmt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

/// Signed mono PCM at 16 kHz. No stream retains more than 8 MiB of PCM.
pub const SAMPLE_RATE: usize = 16_000;
pub const MAX_SAMPLES: usize = 4 * 1024 * 1024;

/// License notices for the native device backend.
pub const NOTICES: &str = include_str!("../AUDIO-LICENSES.txt");

// Drain the device's buffered periods after the last sample. Cancellation
// instead releases the device immediately, without waiting for this tail.
const TAIL: usize = SAMPLE_RATE / 10;
const NO_PROGRESS: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceError {
    AccessDenied,
    Unavailable,
    Interrupted,
    InvalidLength,
}

impl fmt::Display for DeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::AccessDenied => "Audio access denied. Check system permissions or keep typing.",
            Self::Unavailable => {
                "Audio unavailable. Check the default device and system access or keep typing."
            }
            Self::Interrupted => "Audio device stopped. Reconnect it and try again or keep typing.",
            Self::InvalidLength => "Expected a nonempty recording of at most 8 MiB.",
        })
    }
}

impl std::error::Error for DeviceError {}

impl From<MaudioError> for DeviceError {
    fn from(error: MaudioError) -> Self {
        Self::from_native(error.ma_result())
    }
}

impl DeviceError {
    fn from_native(code: ffi::ma_result) -> Self {
        match code {
            ffi::ma_result_MA_ACCESS_DENIED => Self::AccessDenied,
            ffi::ma_result_MA_DEVICE_NOT_STARTED | ffi::ma_result_MA_DEVICE_NOT_INITIALIZED => {
                Self::Interrupted
            }
            _ => Self::Unavailable,
        }
    }
}

fn system_backends() -> &'static [Backend] {
    &[
        #[cfg(windows)]
        Backend::Wasapi,
        #[cfg(target_os = "macos")]
        Backend::CoreAudio,
        #[cfg(target_os = "linux")]
        Backend::PulseAudio,
        #[cfg(target_os = "linux")]
        Backend::Alsa,
    ]
}

fn context(backends: &[Backend]) -> Result<Context, DeviceError> {
    // An empty native preference list would allow fallback to a null device.
    if backends.is_empty() {
        return Err(DeviceError::Unavailable);
    }
    Ok(ContextBuilder::new()
        .preferred_backends(backends.iter().copied())
        .build()?)
}

struct Progress {
    observed: usize,
    moved_at: Instant,
    end: usize,
}

impl Progress {
    fn check(&mut self, running: bool, position: usize, now: Instant) -> Result<bool, DeviceError> {
        if !running {
            return Err(DeviceError::Interrupted);
        }
        if position >= self.end {
            return Ok(true);
        }
        if position != self.observed {
            self.observed = position;
            self.moved_at = now;
        } else if now.duration_since(self.moved_at) >= NO_PROGRESS {
            return Err(DeviceError::Interrupted);
        }
        Ok(false)
    }
}

// maudio 0.1.16 can retain the callback if native initialization fails.
// Only the stream owns the PCM. Callbacks borrow it for one invocation.
struct Buffer<T> {
    samples: T,
    cursor: AtomicUsize,
}

impl<T> Buffer<T> {
    fn new(samples: T) -> Arc<Self> {
        Arc::new(Self {
            samples,
            cursor: AtomicUsize::new(0),
        })
    }
}

impl Buffer<Mutex<Vec<i16>>> {
    fn capture(
        self: &Arc<Self>,
        limit: usize,
    ) -> impl FnMut(CallBackDevice, &[i16]) + Send + 'static {
        let writer = Arc::downgrade(self);
        move |_, input| {
            // Never block the callback on another thread or grow the buffer.
            if let Some(buffer) = writer.upgrade()
                && let Ok(mut out) = buffer.samples.try_lock()
            {
                record(&mut out, input, limit);
                buffer.cursor.store(out.len(), Ordering::Relaxed);
            }
        }
    }
}

impl Buffer<Vec<i16>> {
    fn playback(self: &Arc<Self>) -> impl FnMut(CallBackDevice, &mut [i16]) + Send + 'static {
        let reader = Arc::downgrade(self);
        let mut position = 0;
        move |_, output| {
            let Some(buffer) = reader.upgrade() else {
                output.fill(0);
                return;
            };
            position = render(&buffer.samples, position, output);
            buffer.cursor.store(position, Ordering::Relaxed);
        }
    }
}

struct Stream<T> {
    device: Device<i16>,
    buffer: Arc<Buffer<T>>,
    progress: Progress,
}

impl<T> Stream<T> {
    fn start(
        mut device: Device<i16>,
        buffer: Arc<Buffer<T>>,
        end: usize,
    ) -> Result<Self, DeviceError> {
        device.device_start()?;
        Ok(Self {
            device,
            buffer,
            progress: Progress {
                observed: 0,
                moved_at: Instant::now(),
                end,
            },
        })
    }

    fn complete(&mut self) -> Result<bool, DeviceError> {
        let running = self.device.is_started() && !self.device.data_callback_panicked();
        self.progress.check(
            running,
            self.buffer.cursor.load(Ordering::Relaxed),
            Instant::now(),
        )
    }
}

/// One explicit recording. Drop without finishing to discard the recording.
#[must_use]
pub struct Capture(Stream<Mutex<Vec<i16>>>);

impl Capture {
    pub fn start() -> Result<Self, DeviceError> {
        Self::open(system_backends(), MAX_SAMPLES)
    }

    fn open(backends: &[Backend], limit: usize) -> Result<Self, DeviceError> {
        let context = context(backends)?;
        let buffer = Buffer::new(Mutex::new(Vec::with_capacity(limit)));
        let device = DeviceBuilder::capture()
            .i16()
            .context(&context)
            .sample_rate(SampleRate::Sr16000)
            .capture_channels(1)
            .with_callback(buffer.capture(limit))?;
        Ok(Self(Stream::start(device, buffer, limit)?))
    }

    /// The sample cap ends capture. Quiet periods do not.
    pub fn full(&mut self) -> Result<bool, DeviceError> {
        self.0.complete()
    }

    /// Stop on request or at the sample bound. Do not return partial data
    /// from a lost, failed or stalled device.
    pub fn finish(mut self) -> Result<Vec<i16>, DeviceError> {
        self.full()?;
        self.0.device.device_stop()?;
        drop(self.0.device);
        Arc::try_unwrap(self.0.buffer)
            .map_err(|_| DeviceError::Interrupted)?
            .samples
            .into_inner()
            .map_err(|_| DeviceError::Interrupted)
    }
}

fn record(out: &mut Vec<i16>, input: &[i16], limit: usize) {
    let take = input.len().min(limit - out.len());
    out.extend_from_slice(&input[..take]);
}

/// One playback. Drop to silence it, including before starting a recording.
#[must_use]
pub struct Playback(Stream<Vec<i16>>);

impl Playback {
    pub fn start(samples: Vec<i16>) -> Result<Self, DeviceError> {
        Self::open(system_backends(), samples)
    }

    fn open(backends: &[Backend], samples: Vec<i16>) -> Result<Self, DeviceError> {
        if !(1..=MAX_SAMPLES).contains(&samples.len()) {
            return Err(DeviceError::InvalidLength);
        }
        let context = context(backends)?;
        let end = samples.len() + TAIL;
        let buffer = Buffer::new(samples);
        let device = DeviceBuilder::playback()
            .i16()
            .context(&context)
            .sample_rate(SampleRate::Sr16000)
            .playback_channels(1)
            .with_callback(buffer.playback())?;
        Ok(Self(Stream::start(device, buffer, end)?))
    }

    pub fn finished(&mut self) -> Result<bool, DeviceError> {
        self.0.complete()
    }
}

fn render(samples: &[i16], position: usize, output: &mut [i16]) -> usize {
    let remaining = samples.get(position..).unwrap_or_default();
    let take = remaining.len().min(output.len());
    output[..take].copy_from_slice(&remaining[..take]);
    output[take..].fill(0);
    (position + output.len()).min(samples.len() + TAIL)
}

#[cfg(test)]
mod tests;

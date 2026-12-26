//! One preparation path for untrusted image input. The resulting message
//! carries pixels only. Never forward a file path or a server-supplied URL.

use std::io::Cursor;

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{
    AnimationDecoder, DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageFormat,
    Limits,
    codecs::{gif::GifDecoder, jpeg::JpegDecoder, png::PngDecoder, webp::WebPDecoder},
    imageops::FilterType,
};
use kuru_core::{ContentBlock, ImageData};
use kuru_platform::clipboard;

#[cfg(test)]
mod tests;

/// Isolated, deterministic PNG input shared by native conversation fixtures.
#[cfg(any(test, feature = "test-support"))]
#[allow(
    clippy::expect_used,
    reason = "a fixture encoding failure must fail the test"
)]
pub fn fixture_png(width: u32, height: u32) -> Vec<u8> {
    let pixels = image::RgbImage::from_pixel(width, height, image::Rgb([23, 116, 157]));
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgb8)
        .expect("encode PNG fixture");
    bytes
}

#[cfg(any(test, feature = "test-support"))]
#[allow(
    clippy::unwrap_used,
    reason = "a fixture encoding failure must fail the test"
)]
pub fn fixture_animated_gif() -> Vec<u8> {
    use image::{Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};
    let mut animated = Vec::new();
    {
        let mut writer = GifEncoder::new(&mut animated);
        for value in [1, 2] {
            let pixels = RgbaImage::from_pixel(8, 4, Rgba([100, 0, value, 255]));
            writer.encode_frame(Frame::new(pixels)).unwrap();
        }
    }
    animated
}

// Installed only by a dedicated terminal fixture child, before its event
// loop starts. An empty test selection must never read the real clipboard.
#[cfg(feature = "test-support")]
static TEST_CLIPBOARD: std::sync::OnceLock<fn() -> Option<Vec<u8>>> = std::sync::OnceLock::new();

#[cfg(feature = "test-support")]
#[allow(
    clippy::expect_used,
    reason = "a fixture child must install its clipboard once"
)]
pub fn fixture_clipboard(source: fn() -> Option<Vec<u8>>) {
    TEST_CLIPBOARD.set(source).expect("fresh clipboard fixture");
}

/// File readers must also enforce this limit while reading.
pub const MAX_SOURCE_BYTES: usize = 20 * 1024 * 1024;
/// Leave room for text, receipts and JSON in a 16 MiB typed message.
pub const MAX_MESSAGE_IMAGE_BYTES: usize = 14 * 1024 * 1024;
pub const MAX_IMAGE_COUNT: usize = 1500;
pub(crate) const MAX_DECODED_BYTES: u64 = 128 * 1024 * 1024;
const MAX_SIDE: u32 = 2048;

const DECODE: &str = "image could not be decoded";
const SIZE: &str = "image exceeds the decoded size limit";
const ANIMATION: &str = "animated images are not supported";
pub(crate) const ENCODED: &str = "prepared images exceed the 14 MiB message allowance";

/// A complete optional message may exceed the remaining visual allowance.
/// Other errors (including invalid bytes and unsupported models) are fatal.
#[derive(Debug)]
pub struct RequestLimit(pub(crate) &'static str);

impl std::fmt::Display for RequestLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for RequestLimit {}

/// Ordered, checked pixels for one local submission. Callers prepare one
/// source at a time and only retain the normalized bytes once these checks pass.
#[derive(Clone, Debug, Default)]
pub struct Attachments {
    items: Vec<PreparedImage>,
    bytes: usize,
    decoded: u64,
}

impl Attachments {
    pub fn items(&self) -> &[PreparedImage] {
        &self.items
    }

    pub fn push(&mut self, image: PreparedImage) -> Result<()> {
        ensure!(
            self.items.len() < MAX_IMAGE_COUNT,
            "image count exceeds {MAX_IMAGE_COUNT}"
        );
        let bytes = self.bytes + image.encoded_len();
        let decoded = self.decoded + image.decoded_len();
        ensure!(bytes <= MAX_MESSAGE_IMAGE_BYTES, ENCODED);
        ensure!(decoded <= MAX_DECODED_BYTES, SIZE);
        self.bytes = bytes;
        self.decoded = decoded;
        self.items.push(image);
        Ok(())
    }

    pub fn remove(&mut self, index: usize) -> Option<PreparedImage> {
        self.items.get(index)?;
        let image = self.items.remove(index);
        self.bytes -= image.encoded_len();
        self.decoded -= image.decoded_len();
        Some(image)
    }
}

#[derive(Clone)]
pub struct PreparedImage {
    original: (u32, u32),
    size: (u32, u32),
    png: ImageData,
}

impl std::fmt::Debug for PreparedImage {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("PreparedImage")
            .field("original", &self.original)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl PreparedImage {
    pub async fn from_bytes(bytes: Vec<u8>) -> Result<Self> {
        tokio::task::spawn_blocking(move || Self::from_source(&bytes))
            .await
            .map_err(|_| anyhow::anyhow!(DECODE))?
    }

    /// Read only a desktop image, following a local attach gesture. Native
    /// bitmaps lack an upload file and have a separate transfer allowance.
    pub async fn from_clipboard(cancelled: impl Fn() -> bool + Send + 'static) -> Result<Self> {
        tokio::task::spawn_blocking(move || {
            let limits = clipboard::Limits {
                encoded: MAX_SOURCE_BYTES,
                bitmap: MAX_DECODED_BYTES as usize,
            };
            let read = || {
                #[cfg(feature = "test-support")]
                if let Some(source) = TEST_CLIPBOARD.get() {
                    return source()
                        .map(clipboard::Image::Encoded)
                        .ok_or(clipboard::Error::Unavailable);
                }
                clipboard::read(limits, &cancelled)
            };
            let image = read().map_err(|error| match error {
                clipboard::Error::Unavailable => {
                    anyhow::anyhow!("No accessible clipboard image. Attach by path.")
                }
                clipboard::Error::TooLarge => {
                    anyhow::anyhow!("Clipboard image is too large. Attach a smaller file by path.")
                }
            })?;
            ensure!(!cancelled(), "Selection cancelled");
            Self::from_transfer(image).map_err(|error| anyhow::anyhow!("{error}. Attach by path."))
        })
        .await
        .map_err(|_| anyhow::anyhow!(DECODE))?
    }

    fn from_transfer(image: clipboard::Image) -> Result<Self> {
        match image {
            clipboard::Image::Encoded(bytes) => Self::from_source(&bytes),
            #[cfg(target_os = "macos")]
            clipboard::Image::Tiff(bytes) => {
                let decoder = decoded(image::codecs::tiff::TiffDecoder::new(Cursor::new(bytes)))?;
                prepare(still(decoder)?)
            }
            #[cfg(windows)]
            clipboard::Image::Dib(bytes) => Self::from_dib(bytes),
        }
    }

    /// A CF_DIB block. It has no file header.
    #[cfg(any(windows, test))]
    fn from_dib(mut bytes: Vec<u8>) -> Result<Self> {
        let mut dib = bytes.as_mut_slice();
        // The headerless decoder skips an extra three masks after V4/V5
        // headers, even when the pixels immediately follow the embedded
        // masks. For that exact layout, expose the equivalent V3 prefix
        // (including alpha) in place without moving the pixel buffer.
        if let Some(&[size @ (108 | 124), 0, 0, 0]) = dib.first_chunk()
            && let Some((header, pixels)) = dib.split_at_mut_checked(usize::from(size))
            && header[16..20] == 3u32.to_le_bytes() // BI_BITFIELDS
            && header[32..36] == [0; 4] // no palette
            && header[20..24] == (pixels.len() as u32).to_le_bytes()
        {
            const V3: usize = 56;
            let start = header.len() - V3;
            header.copy_within(..V3, start);
            dib = &mut dib[start..];
            dib[..4].copy_from_slice(&(V3 as u32).to_le_bytes());
        }
        let decoder = decoded(image::codecs::bmp::BmpDecoder::new_without_file_header(
            Cursor::new(dib),
        ))?;
        prepare(still(decoder)?)
    }

    pub(crate) fn from_source(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_SOURCE_BYTES, "image file exceeds 20 MiB");
        prepare(decode(bytes)?)
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.size
    }

    pub fn original_dimensions(&self) -> (u32, u32) {
        self.original
    }

    pub fn encoded_len(&self) -> usize {
        self.png.as_str().len()
    }

    pub(crate) fn decoded_len(&self) -> u64 {
        4 * u64::from(self.size.0) * u64::from(self.size.1)
    }

    pub fn block(&self) -> ContentBlock {
        ContentBlock::Image {
            media_type: "image/png".to_owned(),
            data_base64: self.png.clone(),
        }
    }
}

fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    limits.max_image_width = Some(u16::MAX.into());
    limits.max_image_height = limits.max_image_width;
    limits
}

fn checked<D: ImageDecoder>(mut decoder: D) -> Result<D> {
    let (width, height) = decoder.dimensions();
    ensure!(width > 0 && height > 0, DECODE);
    // A decoder's allocation limit alone may be best effort. Check both
    // the source and the RGBA buffer needed to normalize it.
    ensure!(
        decoder.total_bytes() <= MAX_DECODED_BYTES
            && u64::from(width) * u64::from(height) <= MAX_DECODED_BYTES / 4,
        SIZE
    );
    decoder
        .set_limits(limits())
        .map_err(|_| anyhow::anyhow!(SIZE))?;
    Ok(decoder)
}

fn still(decoder: impl ImageDecoder) -> Result<DynamicImage> {
    let mut decoder = checked(decoder)?;
    let orientation = decoded(decoder.orientation())?;
    let mut pixels = decoded(DynamicImage::from_decoder(decoder))?;
    pixels.apply_orientation(orientation);
    Ok(pixels)
}

fn decoded<T>(value: image::ImageResult<T>) -> Result<T> {
    value.map_err(|err| match err {
        image::ImageError::Limits(_) => anyhow::anyhow!(SIZE),
        _ => anyhow::anyhow!(DECODE),
    })
}

fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    let input = Cursor::new(bytes);
    match image::guess_format(bytes) {
        Ok(ImageFormat::Png) => {
            let decoder = decoded(PngDecoder::with_limits(input, limits()))?;
            ensure!(!decoded(decoder.is_apng())?, ANIMATION);
            still(decoder)
        }
        Ok(ImageFormat::Jpeg) => still(decoded(JpegDecoder::new(input))?),
        Ok(ImageFormat::WebP) => {
            let decoder = decoded(WebPDecoder::new(input))?;
            ensure!(!decoder.has_animation(), ANIMATION);
            still(decoder)
        }
        Ok(ImageFormat::Gif) => {
            let mut decoder = checked(decoded(GifDecoder::new(input))?)?;
            // The iterator counts the canvas, a frame and their composite
            // against one budget, so a canvas that fits needs three times its
            // own size.
            let mut iterator = limits();
            iterator.max_alloc = Some(3 * MAX_DECODED_BYTES);
            decoded(decoder.set_limits(iterator))?;
            let mut frames = decoder.into_frames();
            let first = decoded(frames.next().context(DECODE)?)?;
            ensure!(frames.next().is_none(), ANIMATION);
            Ok(DynamicImage::ImageRgba8(first.into_buffer()))
        }
        _ => bail!("expected a PNG, JPEG, WebP or static GIF image"),
    }
}

fn prepare(mut pixels: DynamicImage) -> Result<PreparedImage> {
    let original = pixels.dimensions();
    if original.0.max(original.1) > MAX_SIDE {
        pixels = pixels.resize(MAX_SIDE, MAX_SIDE, FilterType::Triangle);
    }
    let size = pixels.dimensions();
    let mut png = Vec::new();
    let pixels = if pixels.color().has_alpha() {
        DynamicImage::ImageRgba8(pixels.into_rgba8())
    } else {
        DynamicImage::ImageRgb8(pixels.into_rgb8())
    };
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(pixels.as_bytes(), size.0, size.1, pixels.color().into())
        .map_err(|_| anyhow::anyhow!("image could not be prepared"))?;
    ensure!(
        png.len().div_ceil(3) * 4 <= MAX_MESSAGE_IMAGE_BYTES,
        ENCODED
    );
    Ok(PreparedImage {
        original,
        size,
        png: STANDARD.encode(png).into(),
    })
}

/// Sizing may visit the same row many times. Only the fixed PNG header is
/// needed here. The sender revalidates the complete image before HTTP.
pub(crate) fn stored_size(data: &str) -> Result<(u32, u32)> {
    let mut head = [0u8; 24];
    let prefix = data.as_bytes().get(..32).context(DECODE)?;
    ensure!(
        STANDARD.decode_slice(prefix, &mut head).ok() == Some(head.len())
            && head.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
        DECODE
    );
    let (width, height) = (
        u32::from_be_bytes(head[16..20].try_into()?),
        u32::from_be_bytes(head[20..24].try_into()?),
    );
    ensure!(
        (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height),
        SIZE
    );
    Ok((width, height))
}

pub(crate) fn verify_stored(data: &str) -> Result<()> {
    ensure!(data.len() <= MAX_MESSAGE_IMAGE_BYTES, ENCODED);
    let bytes = STANDARD.decode(data).map_err(|_| anyhow::anyhow!(DECODE))?;
    let pixels = decode(&bytes)?;
    ensure!(pixels.dimensions() == stored_size(data)?, DECODE);
    Ok(())
}

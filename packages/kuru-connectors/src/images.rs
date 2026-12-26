//! One preparation path for untrusted image input. The resulting message
//! carries pixels only. Never forward a file path or a server-supplied URL.

use std::{io::Cursor, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{
    AnimationDecoder, DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageFormat,
    Limits,
    codecs::{gif::GifDecoder, jpeg::JpegDecoder, png::PngDecoder, webp::WebPDecoder},
    imageops::FilterType,
};
use kuru_core::ContentBlock;

#[cfg(test)]
mod tests;

/// File readers must also enforce this limit while reading.
pub const MAX_SOURCE_BYTES: usize = 20 * 1024 * 1024;
/// Leave room for text, receipts and JSON in a 16 MiB typed message.
pub const MAX_MESSAGE_IMAGE_BYTES: usize = 14 * 1024 * 1024;
pub(crate) const MAX_DECODED_BYTES: u64 = 128 * 1024 * 1024;
const MAX_SIDE: u32 = 2048;

const DECODE: &str = "image could not be decoded";
const SIZE: &str = "image exceeds the decoded size limit";
const ANIMATION: &str = "animated images are not supported";
pub(crate) const ENCODED: &str = "prepared images exceed the 14 MiB message allowance";

#[derive(Clone)]
pub struct PreparedImage {
    original: (u32, u32),
    size: (u32, u32),
    png: Arc<str>,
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
        ensure!(bytes.len() <= MAX_SOURCE_BYTES, "image file exceeds 20 MiB");
        tokio::task::spawn_blocking(move || prepare(decode(&bytes)?))
            .await
            .map_err(|_| anyhow::anyhow!(DECODE))?
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.size
    }

    pub fn original_dimensions(&self) -> (u32, u32) {
        self.original
    }

    pub fn encoded_len(&self) -> usize {
        self.png.len()
    }

    pub fn block(&self) -> ContentBlock {
        ContentBlock::Image {
            media_type: "image/png".to_owned(),
            data_base64: self.png.to_string(),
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

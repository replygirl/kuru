use super::*;
use image::{Rgba, RgbaImage};

fn fixture(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
    let mut buffer = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(
        width,
        height,
        Rgba([0, 90, 168, 255]),
    ))
    .write_to(&mut buffer, format)
    .unwrap();
    buffer.into_inner()
}

fn restored(item: &PreparedImage) -> DynamicImage {
    let ContentBlock::Image {
        media_type,
        data_base64,
    } = item.block()
    else {
        panic!("missing image")
    };
    assert_eq!(media_type, "image/png");
    assert_eq!(data_base64.as_str().len(), item.encoded_len());
    image::load_from_memory_with_format(
        &STANDARD.decode(data_base64.as_str()).unwrap(),
        ImageFormat::Png,
    )
    .unwrap()
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn native_bitmaps_share_scaling_but_cannot_be_uploaded_as_files() {
    #[cfg(target_os = "macos")]
    let (format, native) = (ImageFormat::Tiff, clipboard::Image::Tiff);
    #[cfg(windows)]
    let (format, native) = (ImageFormat::Bmp, clipboard::Image::Dib);
    let bytes = fixture(format, 4096, 4);
    assert!(PreparedImage::from_source(&bytes).is_err());
    #[cfg(windows)]
    let bytes = bytes[14..].to_vec(); // CF_DIB has no BITMAPFILEHEADER
    let scaled = PreparedImage::from_transfer(native(bytes)).unwrap();
    assert_eq!(scaled.original_dimensions(), (4096, 4));
    assert_eq!(restored(&scaled).dimensions(), (2048, 2));
    assert!(PreparedImage::from_transfer(native(vec![0; 32])).is_err());
}

#[tokio::test]
async fn cancelled_clipboard_capture_never_accesses_the_desktop() {
    #[cfg(feature = "test-support")]
    fixture_clipboard(|| Some(b"private-invalid-clipboard".to_vec()));
    assert!(PreparedImage::from_clipboard(|| true).await.is_err());
    #[cfg(feature = "test-support")]
    {
        let refusal = PreparedImage::from_clipboard(|| false)
            .await
            .unwrap_err()
            .to_string();
        assert!(refusal.contains("Attach by path") && !refusal.contains("private-invalid"));
    }
    let unsupported = clipboard::Image::Encoded(fixture_animated_gif());
    assert_eq!(
        PreparedImage::from_transfer(unsupported)
            .unwrap_err()
            .to_string(),
        ANIMATION
    );
    let excess = clipboard::Image::Encoded(vec![0; MAX_SOURCE_BYTES + 1]);
    assert!(
        PreparedImage::from_transfer(excess)
            .unwrap_err()
            .to_string()
            .contains("20 MiB")
    );
}

#[tokio::test]
async fn local_attachments_refuse_overflow_without_changing_the_draft() {
    let mut group = Attachments::default();
    let small = PreparedImage::from_bytes(fixture(ImageFormat::Png, 1, 2))
        .await
        .unwrap();
    for _ in 0..MAX_IMAGE_COUNT {
        group.push(small.clone()).unwrap();
    }
    assert!(
        group
            .push(small.clone())
            .unwrap_err()
            .to_string()
            .contains("count")
    );
    assert_eq!(group.items().len(), MAX_IMAGE_COUNT);
    assert!(group.remove(MAX_IMAGE_COUNT).is_none());
    assert_eq!(group.remove(1).unwrap().dimensions(), (1, 2));
    group.push(small.clone()).unwrap();
    let mut group = Attachments::default();
    // Force each independent budget without allocating a decoded 128 MiB.
    let mut big = small.clone();
    big.size = (MAX_SIDE, MAX_SIDE);
    for _ in 0..8 {
        group.push(big.clone()).unwrap();
    }
    assert_eq!(group.push(big).unwrap_err().to_string(), SIZE);
    assert_eq!(group.items().len(), 8);
    group.remove(0).unwrap();
    let mut large = small.clone();
    large.png = "A".repeat(MAX_MESSAGE_IMAGE_BYTES / 8).into();
    for _ in 0..7 {
        group.push(large.clone()).unwrap();
    }
    assert_eq!(group.push(large).unwrap_err().to_string(), ENCODED);
    assert_eq!(group.items().len(), 14);
    group.remove(12).unwrap();
    group.push(small).unwrap();
}

#[tokio::test]
async fn supported_file_bytes_become_real_pixels_without_trailing_data() {
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::WebP,
        ImageFormat::Gif,
    ] {
        let mut bytes = fixture(format, 12, 6);
        bytes.extend_from_slice(b"synthetic-trailing-secret");
        let picture = PreparedImage::from_bytes(bytes).await.unwrap();
        assert_eq!(picture.dimensions(), (12, 6));
        assert_eq!(picture.dimensions(), picture.original_dimensions());
        let pixels = restored(&picture);
        assert_eq!(pixels.dimensions(), (12, 6));
        let [r, g, b, _] = pixels.get_pixel(4, 2).0;
        assert!(r < 10 && g.abs_diff(90) <= 10 && b.abs_diff(168) <= 10);
        assert!(!format!("{picture:?}").contains("iVBOR"));
        let packed = STANDARD.decode(picture.png.as_str()).unwrap();
        assert!(!packed.windows(9).any(|s| s == b"synthetic"));
    }
}

#[tokio::test]
async fn resizing_reports_both_shapes_and_keeps_proportions() {
    let picture = PreparedImage::from_bytes(fixture(ImageFormat::Png, 4096, 32))
        .await
        .unwrap();
    assert_eq!(picture.original_dimensions(), (4096, 32));
    assert_eq!(picture.dimensions(), (2048, 16));
    assert_eq!(restored(&picture).dimensions(), (2048, 16));
}

#[tokio::test]
async fn independent_input_bounds_and_animation_fail_without_echoing_the_source() {
    let animated = fixture_animated_gif();
    let mut too_many = fixture(ImageFormat::Gif, 4, 4);
    too_many[6..10].fill(255);
    for (bytes, reason) in [
        (vec![0; MAX_SOURCE_BYTES + 1], "20 MiB"),
        (too_many, SIZE),
        (animated, ANIMATION),
        (b"\x89PNG\r\n\x1a\nprivate".to_vec(), DECODE),
        (b"private".to_vec(), "expected a PNG"),
    ] {
        let error = PreparedImage::from_bytes(bytes)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains(reason), "{error}");
        assert!(!error.contains("private"));
    }
}

/// The documented bound covers one canvas. The decoder keeps up to three.
#[test]
fn a_still_gif_can_use_the_whole_documented_canvas() {
    let mut large = fixture(ImageFormat::Gif, 4, 4);
    large[6..8].copy_from_slice(&5000_u16.to_le_bytes());
    large[8..10].copy_from_slice(&6500_u16.to_le_bytes());
    let pixels = decode(&large).unwrap();
    assert_eq!(pixels.dimensions(), (5000, 6500));
    assert_eq!(pixels.get_pixel(3, 3).0[3], 255);
    assert_eq!(pixels.get_pixel(4, 4).0[3], 0);
    large[8..10].copy_from_slice(&6800_u16.to_le_bytes());
    assert_eq!(decode(&large).unwrap_err().to_string(), SIZE);
}

#[tokio::test]
async fn camera_orientation_is_applied_before_metadata_is_removed() {
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new(&mut bytes);
    // Little-endian TIFF, one IFD0 orientation tag, 90 degrees clockwise.
    encoder.set_exif_metadata(b"II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00".to_vec()).unwrap();
    encoder.encode_image(&DynamicImage::new_rgb8(8, 2)).unwrap();
    let upright = PreparedImage::from_bytes(bytes).await.unwrap();
    assert_eq!(upright.original_dimensions(), (2, 8));
    assert_eq!(restored(&upright).dimensions(), (2, 8));
}

#[test]
fn packed_bitmap_with_embedded_masks_starts_at_the_first_pixel() {
    let file = fixture(ImageFormat::Bmp, 4096, 4);
    assert!(PreparedImage::from_source(&file).is_err());
    let dib = &file[14..];
    assert_eq!(&dib[..4], &108u32.to_le_bytes());
    let mut v5 = dib[..108].to_vec();
    v5[..4].copy_from_slice(&124u32.to_le_bytes());
    v5.resize(124, 0);
    v5.extend_from_slice(&dib[108..]);
    for mut bitmap in [dib.to_vec(), v5] {
        let image = PreparedImage::from_dib(bitmap.clone()).unwrap();
        assert_eq!(image.original_dimensions(), (4096, 4));
        let scaled = restored(&image).to_rgba8();
        assert_eq!(scaled.dimensions(), (2048, 2));
        assert!(scaled.pixels().all(|p| p.0 == [0, 90, 168, 255]));
        bitmap.pop();
        assert!(PreparedImage::from_dib(bitmap).is_err());
    }
}

/// Desktop bitmaps usually have 32 bits per pixel and leave the last byte at
/// zero. That byte is padding, so the picture must stay opaque.
#[test]
fn a_desktop_bitmap_without_alpha_stays_opaque() {
    let red = [0u8, 0, 255, 0];
    let header = |compression: u32| {
        [
            40u32,
            64,
            64,
            1 | (32 << 16),
            compression,
            64 * 64 * 4,
            0,
            0,
            0,
            0,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>()
    };
    let plain = header(0);
    let mut masked = header(3);
    masked.extend(
        [0x00ff_0000u32, 0x0000_ff00, 0x0000_00ff]
            .into_iter()
            .flat_map(u32::to_le_bytes),
    );
    for mut bitmap in [plain, masked] {
        bitmap.extend(red.repeat(64 * 64));
        let prepared = PreparedImage::from_dib(bitmap).unwrap();
        assert_eq!(prepared.original_dimensions(), (64, 64));
        assert!(
            restored(&prepared)
                .to_rgba8()
                .pixels()
                .all(|pixel| pixel.0 == [255, 0, 0, 255])
        );
    }
}

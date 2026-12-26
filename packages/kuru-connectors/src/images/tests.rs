use super::*;
use image::{Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};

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
    assert_eq!(data_base64.len(), item.encoded_len());
    image::load_from_memory_with_format(&STANDARD.decode(data_base64).unwrap(), ImageFormat::Png)
        .unwrap()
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
        let packed = STANDARD.decode(&*picture.png).unwrap();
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
    let mut animated = Vec::new();
    {
        let mut writer = GifEncoder::new(&mut animated);
        for value in [1, 2] {
            let pixels = RgbaImage::from_pixel(8, 4, Rgba([100, 0, value, 255]));
            writer.encode_frame(Frame::new(pixels)).unwrap();
        }
    }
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

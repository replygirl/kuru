use super::{Error, Image, Limits, check};
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;

pub(super) fn read(limits: Limits) -> Result<Image, Error> {
    autoreleasepool(|_| image(&NSPasteboard::generalPasteboard(), limits))
}

fn image(board: &NSPasteboard, limits: Limits) -> Result<Image, Error> {
    for kind in [
        "public.png",
        "public.jpeg",
        "org.webmproject.webp",
        "com.compuserve.gif",
        "public.tiff",
    ] {
        if let Some(data) = board.dataForType(&NSString::from_str(kind)) {
            if kind == "public.tiff" {
                check(data.len(), limits.bitmap)?;
                return Ok(Image::Tiff(data.to_vec()));
            }
            check(data.len(), limits.encoded)?;
            return Ok(Image::Encoded(data.to_vec()));
        }
    }
    Err(Error::Unavailable)
}

#[cfg(feature = "test-support")]
pub fn check_private_image(png: &[u8]) {
    use objc2_foundation::NSData;
    autoreleasepool(|_| {
        let board = NSPasteboard::pasteboardWithUniqueName();
        let limits = Limits {
            encoded: png.len(),
            bitmap: png.len(),
        };
        board.clearContents();
        assert!(matches!(image(&board, limits), Err(Error::Unavailable)));
        assert!(board.setData_forType(
            Some(&NSData::with_bytes(png)),
            &NSString::from_str("public.png")
        ));
        assert!(matches!(image(&board, limits), Ok(Image::Encoded(bytes)) if bytes == png));
        assert!(matches!(
            image(
                &board,
                Limits {
                    encoded: 1,
                    ..limits
                }
            ),
            Err(Error::TooLarge)
        ));
        board.clearContents();
    });
}

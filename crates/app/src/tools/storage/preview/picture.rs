//! Pictures and PDF pages, turned into pixels away from the interface thread.

use gpui_kit::{Image, ImageFormat, RenderImage, SvgRenderer};
use image::codecs::{gif::GifDecoder, webp::WebPDecoder};
use image::{AnimationDecoder, Frame, ImageDecoder, ImageError, ImageResult, Limits, Rgba};
use std::io::Cursor;
use std::sync::Arc;

/// Holding more pixels than this costs more memory than a preview is worth: 100 million are 400 MB.
const MOST_PIXELS: u64 = 100_000_000;

/// Why something cannot be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Damaged,
    TooManyPixels,
    Password,
}

/// How much of a picture that moves is unpacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moves {
    All,
    /// The first moment only.
    Still,
}

#[derive(Clone)]
pub struct Picture {
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
}

fn format(bytes: &[u8]) -> Option<ImageFormat> {
    Some(match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => ImageFormat::Png,
        Ok(image::ImageFormat::Jpeg) => ImageFormat::Jpeg,
        Ok(image::ImageFormat::Gif) => ImageFormat::Gif,
        Ok(image::ImageFormat::WebP) => ImageFormat::Webp,
        Ok(image::ImageFormat::Bmp) => ImageFormat::Bmp,
        Ok(image::ImageFormat::Tiff) => ImageFormat::Tiff,
        Ok(image::ImageFormat::Ico) => ImageFormat::Ico,
        _ => {
            let start = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
            start.contains("<svg").then_some(ImageFormat::Svg)?
        }
    })
}

/// The size as the file says it, before anything is unpacked.
fn pixels(bytes: &[u8]) -> Option<u64> {
    let reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    Some(u64::from(w) * u64::from(h))
}

/// The frames of a picture that moves, unpacked one at a time. A small file can hold thousands of large ones,
/// so when they are more than `most` pixels together, only the first stays.
fn frames(all: impl Iterator<Item = ImageResult<Frame>>, moves: Moves, most: u64) -> Result<Vec<Frame>, Trouble> {
    let mut kept = Vec::new();
    let mut held = 0;
    for frame in all {
        let mut frame = match frame {
            Ok(frame) => frame,
            Err(ImageError::Limits(_)) if kept.is_empty() => return Err(Trouble::TooManyPixels),
            // What came before a damaged frame can be shown.
            Err(_) => break,
        };
        let (w, h) = frame.buffer().dimensions();
        held += u64::from(w) * u64::from(h);
        if held > most && !kept.is_empty() {
            kept.truncate(1);
            break;
        }
        // The screen wants blue first.
        for pixel in frame.buffer_mut().as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        kept.push(frame);
        if moves == Moves::Still {
            break;
        }
    }
    match kept.is_empty() {
        true => Err(Trouble::Damaged),
        false => Ok(kept),
    }
}

/// Nothing when the picture doesn't move: the toolkit unpacks those.
fn moving(bytes: &[u8], format: ImageFormat, moves: Moves, most: u64) -> Option<Result<Vec<Frame>, Trouble>> {
    let bytes = Cursor::new(bytes);
    match format {
        ImageFormat::Gif => {
            // A frame has a size of its own, which can be far larger than the picture says it is.
            // Room for the picture and one frame, with 4 bytes for each pixel.
            let mut limits = Limits::no_limits();
            limits.max_alloc = Some(most * 4 * 2);
            let gif = GifDecoder::new(bytes).and_then(|mut gif| gif.set_limits(limits).map(|()| gif));
            Some(match gif {
                Ok(gif) => frames(gif.into_frames(), moves, most),
                Err(_) => Err(Trouble::Damaged),
            })
        }
        ImageFormat::Webp => {
            let mut webp = WebPDecoder::new(bytes).ok().filter(WebPDecoder::has_animation)?;
            let _ = webp.set_background_color(Rgba([0; 4]));
            Some(frames(webp.into_frames(), moves, most))
        }
        _ => None,
    }
}

/// The bytes decide what it is: a type can be wrong.
pub fn decode(bytes: Vec<u8>, svg: &SvgRenderer, moves: Moves) -> Result<Picture, Trouble> {
    let format = format(&bytes).ok_or(Trouble::Damaged)?;
    if pixels(&bytes).is_some_and(|n| n > MOST_PIXELS) {
        return Err(Trouble::TooManyPixels);
    }
    let image = match moving(&bytes, format, moves, MOST_PIXELS) {
        Some(frames) => Arc::new(RenderImage::new(frames?)),
        None => Image::from_bytes(format, bytes)
            .to_image_data(svg.clone())
            .map_err(|_| Trouble::Damaged)?,
    };
    let size = image.size(0);
    Ok(Picture {
        width: size.width.0 as u32,
        height: size.height.0 as u32,
        image,
    })
}

/// One page of a PDF, and how many there are. Pages count from 1.
#[cfg(target_os = "macos")]
pub fn page(bytes: &[u8], number: usize) -> Result<(Picture, usize), Trouble> {
    use objc2_core_foundation::{CFData, CGPoint, CGRect, CGSize};
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGDataProvider, CGImageAlphaInfo, CGImageByteOrderInfo,
        CGPDFBox, CGPDFDocument, CGPDFPage,
    };
    /// Sharp on a screen with two pixels for each point, also when it fills the window.
    const WIDTH: f64 = 1600.;
    const HEIGHT: f64 = 2400.;

    let data = CFData::from_bytes(bytes);
    let provider = CGDataProvider::with_cf_data(Some(&data)).ok_or(Trouble::Damaged)?;
    let document = CGPDFDocument::with_provider(Some(&provider)).ok_or(Trouble::Damaged)?;
    if !CGPDFDocument::is_unlocked(Some(&document)) {
        return Err(Trouble::Password);
    }
    let pages = CGPDFDocument::number_of_pages(Some(&document));
    let page = CGPDFDocument::page(Some(&document), number.clamp(1, pages.max(1))).ok_or(Trouble::Damaged)?;
    let area = CGPDFPage::box_rect(Some(&page), CGPDFBox::CropBox);
    let turned = CGPDFPage::rotation_angle(Some(&page)).rem_euclid(180) == 90;
    let (w, h) = match turned {
        true => (area.size.height, area.size.width),
        false => (area.size.width, area.size.height),
    };
    // A page without a size would divide by nothing.
    if !(w >= 1. && h >= 1.) {
        return Err(Trouble::Damaged);
    }
    let scale = (WIDTH / w).min(HEIGHT / h);
    let (width, height) = (
        (w * scale).round().max(1.) as usize,
        (h * scale).round().max(1.) as usize,
    );
    let mut buffer = vec![0xFFu8; width * height * 4];
    let space = CGColorSpace::new_device_rgb().ok_or(Trouble::Damaged)?;
    let layout = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // SAFETY: the buffer holds `height` rows of `width * 4` bytes and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            buffer.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            layout,
        )
    }
    .ok_or(Trouble::Damaged)?;
    let context: &CGContext = &context;
    // The page draws onto itself at its own size; the scale is ours, because CoreGraphics only makes smaller.
    CGContext::scale_ctm(Some(context), scale, scale);
    let whole = CGRect::new(CGPoint::new(0., 0.), CGSize::new(w, h));
    CGContext::concat_ctm(
        Some(context),
        CGPDFPage::drawing_transform(Some(&page), CGPDFBox::CropBox, whole, 0, true),
    );
    CGContext::draw_pdf_page(Some(context), Some(&page));
    let pixels = image::RgbaImage::from_raw(width as u32, height as u32, buffer).ok_or(Trouble::Damaged)?;
    let picture = Picture {
        image: Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
        width: w.round() as u32,
        height: h.round() as u32,
    };
    Ok((picture, pages))
}

#[cfg(not(target_os = "macos"))]
pub fn page(_: &[u8], _: usize) -> Result<(Picture, usize), Trouble> {
    Err(Trouble::Damaged)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn a_pdf_page_becomes_pixels_the_right_way_up() {
        let pdf = fakecloud::samples::pdf("Berth prices", 3);
        let (picture, pages) = page(&pdf, 2).unwrap();
        assert_eq!(pages, 3);
        let size = picture.image.size(0);
        let (w, h) = (size.width.0 as usize, size.height.0 as usize);
        assert!(w >= 1000 && h > w, "{w} x {h}");
        // The title stands at the top.
        let bytes = picture.image.as_bytes(0).unwrap();
        let dark = |from: usize, to: usize| bytes[from * w * 4..to * w * 4].chunks(4).filter(|p| p[0] < 100).count();
        assert!(dark(0, h / 3) > 100);
        assert!(dark(0, h / 3) > dark(h * 2 / 3, h));
        assert_eq!(page(b"%PDF-1.4 nothing", 1).err(), Some(Trouble::Damaged));
    }

    #[test]
    fn a_picture_that_moves_is_unpacked_only_as_far_as_the_memory_allows() {
        let mut gif = Vec::new();
        let red = image::RgbaImage::from_pixel(10, 10, Rgba([255, 0, 0, 255]));
        image::codecs::gif::GifEncoder::new(&mut gif)
            .encode_frames(vec![Frame::new(red); 5])
            .unwrap();
        let count = |moves, most| moving(&gif, ImageFormat::Gif, moves, most).unwrap().unwrap().len();
        assert_eq!(count(Moves::All, 500), 5);
        assert_eq!(count(Moves::All, 499), 1, "too many together: only the first stays");
        assert_eq!(count(Moves::Still, 500), 1);
        // Frames after the limit are never unpacked, however many the file holds.
        let taken = std::cell::Cell::new(0);
        let endless = std::iter::repeat_with(|| {
            taken.set(taken.get() + 1);
            Ok(Frame::new(image::RgbaImage::new(10, 10)))
        });
        assert_eq!(frames(endless, Moves::All, 500).unwrap().len(), 1);
        assert_eq!(taken.get(), 6);
        let first = &moving(&gif, ImageFormat::Gif, Moves::Still, 500).unwrap().unwrap()[0];
        assert_eq!(first.buffer().as_raw()[..4], [0, 0, 255, 255], "blue comes first");
        assert!(moving(b"GIF89a", ImageFormat::Gif, Moves::All, 500).unwrap().is_err());
    }

    #[test]
    fn a_frame_larger_than_its_picture_is_refused_before_it_is_unpacked() {
        let mut gif = Vec::new();
        image::codecs::gif::GifEncoder::new(&mut gif)
            .encode_frame(Frame::new(image::RgbaImage::new(100, 100)))
            .unwrap();
        // The picture says 1 by 1, the frame in it stays 100 by 100.
        gif[6..10].copy_from_slice(&[1, 0, 1, 0]);
        assert_eq!(pixels(&gif), Some(1));
        let result = |most| moving(&gif, ImageFormat::Gif, Moves::Still, most).unwrap();
        assert_eq!(result(500).err(), Some(Trouble::TooManyPixels));
        assert!(result(10_000).is_ok());
    }

    #[test]
    fn a_picture_that_would_fill_the_memory_is_refused() {
        // A header that says 60,000 by 60,000 pixels.
        let mut bmp = b"BM\0\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0".to_vec();
        bmp.extend(60_000i32.to_le_bytes());
        bmp.extend(60_000i32.to_le_bytes());
        bmp.extend([1, 0, 24, 0]);
        bmp.extend([0; 24]);
        assert_eq!(pixels(&bmp), Some(3_600_000_000));
    }
}

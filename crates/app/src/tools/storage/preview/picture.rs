//! Pictures and PDF pages, turned into pixels away from the interface thread.

use gpui_kit::{Image, ImageFormat, RenderImage, SvgRenderer};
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
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    Some(u64::from(w) * u64::from(h))
}

/// The bytes decide what it is: a type can be wrong.
pub fn decode(bytes: Vec<u8>, svg: &SvgRenderer) -> Result<Picture, Trouble> {
    let format = format(&bytes).ok_or(Trouble::Damaged)?;
    if pixels(&bytes).is_some_and(|n| n > MOST_PIXELS) {
        return Err(Trouble::TooManyPixels);
    }
    let image = Image::from_bytes(format, bytes)
        .to_image_data(svg.clone())
        .map_err(|_| Trouble::Damaged)?;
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

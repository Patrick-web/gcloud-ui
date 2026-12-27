//! Small still pictures of files, for the questions about them.

use super::picture::{self, Moves, Picture};
use super::state::clock;
use crate::ui::files::{Look, Still, Stills};
use cloud_core::storage::kind::{self, Kind};
use gpui_kit::{App, AppContext as _, Entity, RenderImage, SvgRenderer};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Twice as wide as a question, for sharp screens.
const WIDEST: u32 = 1120;

/// Where the picture of a file comes from.
#[derive(Clone)]
pub enum Source {
    /// It is shown already.
    Ready(Still),
    /// A file on this Mac.
    File(PathBuf, Kind),
}

impl Source {
    /// Nothing when this kind has no picture, or when the file is too large to make one of.
    pub fn local(path: PathBuf, size: u64) -> Option<Self> {
        let name = path.to_string_lossy();
        let kind = kind::kind(kind::content_type(&name), &name);
        // Only a moment of a film is read, however long it is.
        let fits = kind == Kind::Video || kind.limit().is_some_and(|most| size <= most);
        let shows = matches!(kind, Kind::Image | Kind::Pdf | Kind::Video);
        (shows && fits && size > 0).then_some(Self::File(path, kind))
    }
}

/// The pictures of the first files, made one after the other. The work stops when they are let go.
pub fn stills(sources: impl Iterator<Item = Option<Source>>, cx: &mut App) -> Entity<Stills> {
    let sources: Vec<_> = sources.take(Stills::most()).collect();
    let looks = sources
        .iter()
        .map(|s| match s {
            Some(Source::Ready(still)) => Look::Here(still.clone()),
            Some(Source::File(..)) => Look::Coming,
            None => Look::Icon,
        })
        .collect();
    let svg = cx.svg_renderer();
    cx.new(|cx| {
        let mut all = Stills::new(looks, cx);
        all.work = Some(cx.spawn(async move |this, cx| {
            for (at, source) in sources.into_iter().enumerate() {
                let Some(Source::File(path, kind)) = source else {
                    continue;
                };
                let svg = svg.clone();
                let made = cx.background_spawn(async move { make(&path, kind, &svg) }).await;
                let look = made.map_or(Look::Icon, Look::Here);
                if this.update(cx, |all, cx| all.set(at, look, cx)).is_err() {
                    return;
                }
            }
        }));
        all
    })
}

fn make(path: &Path, kind: Kind, svg: &SvgRenderer) -> Option<Still> {
    let plain = |p: Picture| Still {
        image: small(p.image),
        length: None,
    };
    match kind {
        Kind::Image => picture::decode(std::fs::read(path).ok()?, svg, Moves::Still)
            .ok()
            .map(plain),
        Kind::Pdf => picture::page(&std::fs::read(path).ok()?, 1).ok().map(|(p, _)| plain(p)),
        Kind::Video => film(path).map(|(image, seconds)| Still {
            image,
            length: Some(clock(seconds).into()),
        }),
        _ => None,
    }
}

/// The first moment only, and no more pixels than are shown.
fn small(image: Arc<RenderImage>) -> Arc<RenderImage> {
    let size = image.size(0);
    let (w, h) = (size.width.0.max(1) as u32, size.height.0.max(1) as u32);
    if w.max(h) <= WIDEST && image.frame_count() == 1 {
        return image;
    }
    let Some(all) = image
        .as_bytes(0)
        .and_then(|b| image::RgbaImage::from_raw(w, h, b.to_vec()))
    else {
        return image;
    };
    let by = (f64::from(WIDEST) / f64::from(w.max(h))).min(1.);
    let to = |side: u32| ((f64::from(side) * by).round() as u32).max(1);
    let less = image::imageops::thumbnail(&all, to(w), to(h));
    Arc::new(RenderImage::new(vec![image::Frame::new(less)]))
}

/// A moment near the beginning, because the very first one is often black, and the length in seconds.
#[cfg(target_os = "macos")]
fn film(path: &Path) -> Option<(Arc<RenderImage>, f64)> {
    use objc2_av_foundation::{AVAsset, AVAssetImageGenerator};
    use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo,
        kCGColorSpaceSRGB,
    };
    use objc2_core_media::CMTime;
    use objc2_foundation::{NSString, NSURL};

    let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?));
    // SAFETY: the asset and the generator are made, used and let go on this thread.
    let (image, seconds) = unsafe {
        let asset = AVAsset::assetWithURL(&url);
        #[allow(deprecated)]
        let seconds = asset.duration().seconds();
        if !seconds.is_finite() || seconds <= 0. {
            return None;
        }
        let generator = AVAssetImageGenerator::assetImageGeneratorWithAsset(&asset);
        generator.setAppliesPreferredTrackTransform(true);
        generator.setMaximumSize(CGSize::new(f64::from(WIDEST), f64::from(WIDEST)));
        let moment = CMTime::with_seconds((seconds / 10.).min(1.), 600);
        #[allow(deprecated)]
        let image = generator
            .copyCGImageAtTime_actualTime_error(moment, std::ptr::null_mut())
            .ok()?;
        (CFRetained::from(image), seconds)
    };
    let (width, height) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    if width == 0 || height == 0 {
        return None;
    }
    let mut buffer = vec![0u8; width * height * 4];
    // SAFETY: a constant of the system.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    let layout = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // SAFETY: the buffer has a row of `width * 4` bytes for each of `height` rows, and outlives the context.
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
    }?;
    let whole = CGRect::new(CGPoint::new(0., 0.), CGSize::new(width as f64, height as f64));
    CGContext::draw_image(Some(&context), whole, Some(&image));
    drop(context);
    let pixels = image::RgbaImage::from_raw(width as u32, height as u32, buffer)?;
    Some((Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])), seconds))
}

#[cfg(not(target_os = "macos"))]
fn film(_: &Path) -> Option<(Arc<RenderImage>, f64)> {
    None
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn a_film_gives_a_moment_and_its_length() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fakecloud/assets/harbour.mp4");
        let (image, seconds) = film(&path).expect("a picture");
        assert!(seconds > 0.5, "{seconds}");
        let bytes = image.as_bytes(0).unwrap();
        let first = &bytes[..4];
        assert!(bytes.chunks(4).any(|p| p != first), "it is not one empty area");
        assert!(bytes.chunks(4).all(|p| p[3] == 0xFF), "nothing shines through");
    }

    #[test]
    fn what_is_no_film_gives_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.mp4");
        std::fs::write(&path, b"these are only words").unwrap();
        assert!(film(&path).is_none());
    }

    #[test]
    fn a_large_picture_is_kept_small() {
        let one = |w, h| image::Frame::new(image::RgbaImage::new(w, h));
        let image = |frames| Arc::new(RenderImage::new(frames));
        let side = |i: Arc<RenderImage>| (i.size(0).width.0, i.size(0).height.0);
        assert_eq!(side(small(image(vec![one(4000, 2000)]))), (1120, 560));
        assert_eq!(side(small(image(vec![one(300, 200)]))), (300, 200));
        // Of one that moves, the first moment.
        assert_eq!(small(image(vec![one(9, 9), one(9, 9)])).frame_count(), 1);
    }

    #[test]
    fn only_what_can_be_shown_is_read() {
        let of = |name: &str, size| Source::local(name.into(), size).is_some();
        assert!(of("dawn.PNG", 9) && of("prices.pdf", 9) && of("harbour.mp4", 9_000_000_000));
        assert!(!of("notes.txt", 9) && !of("song.mp3", 9) && !of("empty.png", 0));
        assert!(!of("poster.png", 31 * 1024 * 1024), "too large to wait for");
    }
}

//! Plays a sound or a film from a file on this Mac.

use gpui_kit::{App, Global};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    NotYet,
    Yes,
    /// macOS cannot play it.
    Never,
}

/// Times are in seconds.
pub trait Playing {
    fn ready(&self) -> Ready;
    fn length(&self) -> f64;
    fn position(&self) -> f64;
    fn is_playing(&self) -> bool;
    fn play(&self);
    fn pause(&self);
    fn go_to(&self, position: f64);
    /// The picture of this moment. A sound has none.
    #[cfg(target_os = "macos")]
    fn frame(&self) -> Option<Frame>;
}

#[cfg(target_os = "macos")]
pub type Frame = objc2_core_foundation::CFRetained<objc2_core_video::CVPixelBuffer>;

pub type Opener = fn(&Path) -> Option<Box<dyn Playing>>;

/// Who plays. Tests put something else here, because macOS only plays on the main thread.
pub struct Player(pub Opener);

impl Global for Player {}

pub fn open(path: &Path, cx: &App) -> Option<Box<dyn Playing>> {
    match cx.try_global::<Player>() {
        Some(p) => (p.0)(path),
        None => mac::open(path),
    }
}

#[cfg(not(target_os = "macos"))]
mod mac {
    pub fn open(_: &std::path::Path) -> Option<Box<dyn super::Playing>> {
        None
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{Frame, Playing, Ready};
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{AnyThread as _, MainThreadMarker};
    use objc2_av_foundation::{AVPlayer, AVPlayerItem, AVPlayerItemStatus, AVPlayerItemVideoOutput};
    use objc2_core_foundation::CFRetained;
    use objc2_core_media::{CMTime, kCMTimeZero};
    use objc2_core_video::{kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange};
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};
    use std::cell::RefCell;
    use std::path::Path;

    struct Mac {
        player: Retained<AVPlayer>,
        item: Retained<AVPlayerItem>,
        pictures: Retained<AVPlayerItemVideoOutput>,
        last: RefCell<Option<Frame>>,
    }

    pub fn open(path: &Path) -> Option<Box<dyn Playing>> {
        let main = MainThreadMarker::new()?;
        let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?));
        // The renderer takes this form of picture and no other.
        // SAFETY: the key is a constant string, and CFString is NSString under another name.
        let key: &NSString = unsafe { &*std::ptr::from_ref(kCVPixelBufferPixelFormatTypeKey).cast() };
        let form = NSNumber::new_u32(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange);
        let form: &AnyObject = &form;
        let wishes = NSDictionary::from_slices(&[key], &[form]);
        // SAFETY: called on the main thread, with an attribute of the type that its key asks for.
        unsafe {
            let item = AVPlayerItem::playerItemWithURL(&url, main);
            let pictures =
                AVPlayerItemVideoOutput::initWithPixelBufferAttributes(AVPlayerItemVideoOutput::alloc(), Some(&wishes));
            item.addOutput(&pictures);
            let player = AVPlayer::playerWithPlayerItem(Some(&item), main);
            Some(Box::new(Mac {
                player,
                item,
                pictures,
                last: RefCell::default(),
            }))
        }
    }

    fn seconds(t: CMTime) -> f64 {
        // SAFETY: only reads the value it is given.
        let s = unsafe { t.seconds() };
        if s.is_finite() { s.max(0.) } else { 0. }
    }

    // SAFETY of every block below: the player was made on the main thread and never leaves it.
    impl Playing for Mac {
        fn ready(&self) -> Ready {
            match unsafe { self.item.status() } {
                AVPlayerItemStatus::ReadyToPlay => Ready::Yes,
                AVPlayerItemStatus::Failed => Ready::Never,
                _ => Ready::NotYet,
            }
        }

        fn length(&self) -> f64 {
            seconds(unsafe { self.item.duration() })
        }

        fn position(&self) -> f64 {
            seconds(unsafe { self.player.currentTime() })
        }

        fn is_playing(&self) -> bool {
            unsafe { self.player.rate() > 0. }
        }

        fn play(&self) {
            unsafe { self.player.play() }
        }

        fn pause(&self) {
            unsafe { self.player.pause() }
        }

        fn go_to(&self, position: f64) {
            unsafe {
                let to = CMTime::with_seconds(position, 600);
                self.player
                    .seekToTime_toleranceBefore_toleranceAfter(to, kCMTimeZero, kCMTimeZero);
            }
        }

        fn frame(&self) -> Option<Frame> {
            unsafe {
                let now = self.player.currentTime();
                if self.pictures.hasNewPixelBufferForItemTime(now)
                    && let Some(new) = self
                        .pictures
                        .copyPixelBufferForItemTime_itemTimeForDisplay(now, std::ptr::null_mut())
                {
                    *self.last.borrow_mut() = Some(CFRetained::from(new));
                }
            }
            self.last.borrow().clone()
        }
    }

    impl Drop for Mac {
        fn drop(&mut self) {
            unsafe { self.player.pause() }
        }
    }
}

//! The icon of the app. It is made by `scripts/icon.sh`, and chosen on the page `docs/icon/index.html`.

/// 512 by 512 pixels.
pub const PICTURE: &[u8] = include_bytes!("../assets/icon/icon.png");

/// Shows it in the Dock. An app in a bundle has it already, one that `cargo run` starts has none.
#[cfg(target_os = "macos")]
pub fn show_in_dock() {
    use objc2::{AllocAnyThread as _, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(main) = MainThreadMarker::new() else { return };
    let picture = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(PICTURE));
    if let Some(picture) = picture {
        // SAFETY: on the main thread, with a picture that was read.
        unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(Some(&picture)) };
    }
}

#[cfg(not(target_os = "macos"))]
pub fn show_in_dock() {}

#[cfg(test)]
mod tests {
    #[test]
    fn the_icon_is_a_square_picture_with_clear_corners() {
        let picture = image::load_from_memory(super::PICTURE).unwrap().to_rgba8();
        assert_eq!(picture.dimensions(), (512, 512));
        assert_eq!(picture.get_pixel(0, 0).0[3], 0, "the corner is clear");
        assert_eq!(picture.get_pixel(256, 70).0[3], 255, "the tile is not");
    }
}

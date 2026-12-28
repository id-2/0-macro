//! Paint only the application image. Leave the badge to the unread-count hook
//! and the Dock menu to the shared status menu actions.
use objc2::{AnyThread, MainThreadMarker, rc::autoreleasepool};
use objc2_app_kit::{NSApplication, NSImage, NSWorkspace};
use objc2_foundation::NSData;

use super::art;

pub(super) fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Called by the main-thread renderer. Decode only the selected 256px frame,
/// never the entire animation, and release temporary objects on this tick.
pub(super) fn paint(state: &str, elapsed: u64, overlay: Option<&[u8]>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    autoreleasepool(|_| {
        let image = if state == "idle" && overlay.is_none() {
            None
        } else {
            let bytes = NSData::with_bytes(overlay.unwrap_or_else(|| art::dock(state, elapsed)));
            NSImage::initWithData(NSImage::alloc(), &bytes)
        };
        // SAFETY: AppKit explicitly accepts nil to restore the bundle image.
        // The main-thread marker and the retained image live through this call.
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(image.as_deref()) };
    });
}

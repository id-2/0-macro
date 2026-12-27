//! Immutable frames, sampled from the web outlines at design time. The native
//! timer can skip unchanged frames and never needs to parse SVG or animate in JS.

mod tracks;

#[cfg(test)]
mod test;

pub(super) const TRAY_SIZE: u32 = tracks::TRAY_SIZE;
pub(super) const INTRO_MS: u64 = tracks::INTRO.0;

#[cfg(any(target_os = "macos", test))]
const DOCK: &[u8] = include_bytes!("art/dock.bin");

#[cfg(target_os = "macos")]
const TRAY: &[u8] = include_bytes!("art/template.rgba");
#[cfg(not(target_os = "macos"))]
const TRAY: &[u8] = include_bytes!("art/tray.rgba");

const TRAY_BYTES: usize = TRAY_SIZE as usize * TRAY_SIZE as usize * 4;

/// Absolute time avoids drift when the event loop stalls or the system sleeps.
/// Zero selects the resting pose of each track when motion is disabled.
pub(super) fn frame_index(state: &str, elapsed_ms: u64) -> usize {
    let (duration, samples) = match state {
        "intro" if elapsed_ms < INTRO_MS => tracks::INTRO,
        "running" => tracks::RUNNING,
        "waiting" => tracks::WAITING,
        "upload" => tracks::UPLOAD,
        "download" => tracks::DOWNLOAD,
        "success" => tracks::SUCCESS,
        "error" => tracks::ERROR,
        _ => tracks::IDLE,
    };

    // Both operands are bounded by the generated track duration and sample count.
    let slot = (elapsed_ms % duration) * samples.len() as u64 / duration;
    samples[slot as usize]
}

/// A single encoded PNG for AppKit with the same inset as the installed ICNS.
#[cfg(any(target_os = "macos", test))]
pub(super) fn dock(state: &str, elapsed_ms: u64) -> &'static [u8] {
    let i = frame_index(state, elapsed_ms);
    &DOCK[tracks::DOCK_OFFSETS[i]..tracks::DOCK_OFFSETS[i + 1]]
}

/// AppKit tints the transparent template. Other hosts get the full-color tile.
pub(super) fn tray(state: &str, elapsed_ms: u64) -> &'static [u8] {
    let start = frame_index(state, elapsed_ms) * TRAY_BYTES;
    &TRAY[start..start + TRAY_BYTES]
}

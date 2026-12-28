//! A single, always looping outline clock, plus orthogonal status overlays.
//! Sampling is done at design time. The renderer sleeps through every hold.
pub(super) mod glass;
#[cfg(target_os = "macos")]
pub(super) mod progress;
mod tracks;

#[cfg(test)]
mod test;

use super::model::Signal;
use tracks::{PERIOD_MS, SAMPLES};

pub(super) const TRAY_SIZE: u32 = tracks::TRAY_SIZE;
pub(super) const INTRO_MS: u64 = PERIOD_MS;

#[cfg(any(target_os = "macos", test))]
const DOCK: &[u8] = include_bytes!("art/dock.bin");

#[cfg(target_os = "macos")]
const TRAY: &[u8] = include_bytes!("art/template.rgba");
#[cfg(not(target_os = "macos"))]
const TRAY: &[u8] = include_bytes!("art/tray.rgba");

const TRAY_BYTES: usize = TRAY_SIZE as usize * TRAY_SIZE as usize * 4;

fn badge(signal: Signal) -> Option<usize> {
    match signal {
        Signal::Intro | Signal::Idle => None,
        Signal::Running => Some(tracks::RUNNING),
        Signal::Waiting => Some(tracks::WAITING),
        Signal::Upload => Some(tracks::UPLOAD),
        Signal::Download => Some(tracks::DOWNLOAD),
        Signal::Success => Some(tracks::SUCCESS),
        Signal::Error => Some(tracks::ERROR),
    }
}

pub(super) fn frame_index(ms: u64) -> usize {
    SAMPLES[((ms % PERIOD_MS) * SAMPLES.len() as u64 / PERIOD_MS) as usize]
}

/// Invert the sample lookup at the next distinct slot. Rounding each deadline
/// independently avoids drift after a late paint. Always wake at loop wrap.
pub(super) fn next_change(ms: u64) -> u64 {
    let position = ms % PERIOD_MS;
    let count = SAMPLES.len() as u64;
    let slot = (position * count / PERIOD_MS) as usize;
    let mut next = slot + 1;
    while next < SAMPLES.len() && SAMPLES[next] == SAMPLES[slot] {
        next += 1;
    }
    (next as u64 * PERIOD_MS).div_ceil(count) - position
}

#[cfg(any(target_os = "macos", test))]
fn dock(index: usize) -> &'static [u8] {
    &DOCK[tracks::DOCK_OFFSETS[index]..tracks::DOCK_OFFSETS[index + 1]]
}

fn tray_frame(index: usize) -> &'static [u8] {
    let start = index * TRAY_BYTES;
    &TRAY[start..start + TRAY_BYTES]
}

pub(super) fn tray(signal: Signal, ms: u64, surface: glass::Surface) -> Vec<u8> {
    let mut pixels = tray_frame(frame_index(ms)).to_vec();
    let template = cfg!(target_os = "macos");
    if !template {
        surface.apply(&mut pixels, TRAY_SIZE as usize, 0, ms);
    }
    if let Some(index) = badge(signal) {
        composite(&mut pixels, tray_frame(index), template);
    }
    pixels
}

// A monochrome menu-bar template has only alpha. Cut out the white glyph and
// its halo before AppKit tints it. Other targets use straight RGBA source-over.
fn composite(base: &mut [u8], overlay: &[u8], template: bool) {
    for (dst, src) in base.chunks_exact_mut(4).zip(overlay.chunks_exact(4)) {
        let alpha = u32::from(src[3]);
        if alpha == 0 {
            continue;
        }
        let behind = u32::from(dst[3]) * (255 - alpha);
        if template {
            dst[3] = ((behind + (255 - u32::from(src[0])) * alpha + 127) / 255) as u8;
        } else {
            let total = behind + alpha * 255;
            for c in 0..3 {
                let value = u32::from(src[c]) * alpha * 255 + u32::from(dst[c]) * behind;
                dst[c] = ((value + total / 2) / total) as u8;
            }
            dst[3] = ((total + 127) / 255) as u8;
        }
    }
}

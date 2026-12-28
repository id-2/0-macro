//! Compose the current letter, status and measured lanes off the AppKit thread.
use super::Signal;
use std::{collections::HashMap, io::Cursor, sync::Arc};

const SIZE: u32 = 256;
const TRACK: [u8; 3] = [197, 221, 237];
const INKS: [[u8; 3]; 3] = [[57, 127, 175], [53, 144, 157], [103, 107, 174]];

fn decode(frame: &[u8]) -> Option<Vec<u8>> {
    let mut reader = png::Decoder::new(Cursor::new(frame)).read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    (info.width == SIZE
        && info.height == SIZE
        && info.color_type == png::ColorType::Rgba
        && info.bit_depth == png::BitDepth::Eight)
        .then_some(pixels)
}

// Cache at most one cycle of encoded frames. Key the cache independently of
// the last *presented* frame: the main thread can reject a stale render.
#[derive(Default)]
pub(in super::super) struct Frames {
    style: Option<(super::glass::Surface, Signal)>,
    measurements: Vec<u8>,
    images: HashMap<usize, Arc<[u8]>>,
}

impl Frames {
    pub(in super::super) fn get(
        &mut self,
        values: &[u8],
        surface: super::glass::Surface,
        signal: Signal,
        ms: u64,
    ) -> Option<Arc<[u8]>> {
        if self.style != Some((surface, signal)) || values != self.measurements {
            self.images.clear();
            self.measurements.clear();
            self.measurements.extend_from_slice(values);
            self.style = Some((surface, signal));
        }
        let index = super::frame_index(ms);
        if let Some(png) = self.images.get(&index) {
            return Some(Arc::clone(png));
        }
        let png: Arc<[u8]> = render(values, surface, signal, ms)?.into();
        self.images.insert(index, Arc::clone(&png));
        Some(png)
    }
}

pub(super) fn render(
    values: &[u8],
    surface: super::glass::Surface,
    signal: Signal,
    ms: u64,
) -> Option<Vec<u8>> {
    if values.len() > INKS.len() {
        return None;
    }
    let mut pixels = decode(super::dock(super::frame_index(ms)))?;
    surface.apply(&mut pixels, SIZE as usize, 26, ms);
    if let Some(index) = super::badge(signal) {
        super::composite(&mut pixels, &decode(super::dock(index))?, false);
    }
    if !values.is_empty() {
        lanes(&mut pixels, values);
    }
    encode(&pixels)
}

// Independent rounded lanes below the moving baseline keep progress visible
// through O and X. A missing measurement draws nothing, never an estimate.
fn lanes(pixels: &mut [u8], values: &[u8]) {
    let width = 132 / values.len();
    for (slot, percent) in values.iter().enumerate() {
        let left = 62 + slot * width + 3;
        let right = left + width - 6;
        for y in 200usize..208 {
            for x in left..right {
                let dx = (x - left).min(right - 1 - x);
                let dy = (y - 200).min(207 - y);
                let r = (3.5 - dx as f32).max(0.0).hypot(3.5 - dy as f32);
                let alpha = (4.5 - r).clamp(0.0, 1.0);
                let color = if (x - left) * 100 < usize::from(*percent) * (right - left) {
                    INKS[slot]
                } else {
                    TRACK
                };
                let start = 4 * (y * SIZE as usize + x);
                for (old, new) in pixels[start..start + 3].iter_mut().zip(color) {
                    *old = (f32::from(*old) * (1.0 - alpha) + f32::from(new) * alpha).round() as u8;
                }
            }
        }
    }
}

fn encode(pixels: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fastest);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(bytes)
}

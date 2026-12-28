//! Tint the existing R at measured percentages, preserving its transparent
//! corners and bevel. These pixels are produced off the AppKit thread.
use std::{io::Cursor, sync::OnceLock};

const SIZE: u32 = 256;
const MASK: &[u8] = include_bytes!("progress.bin");
const TRACK: [u8; 3] = [160, 184, 203];
const INKS: [[u8; 3]; 3] = [[37, 78, 113], [40, 111, 159], [73, 88, 130]];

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

/// One task owns the whole path. A second takes the bowl and leg. With
/// three tasks, the vertical, bowl and leg show independent measurements.
pub(in super::super) fn render(
    values: &[u8],
    surface: super::glass::Surface,
    state: &str,
    ms: u64,
) -> Option<Vec<u8>> {
    if values.len() > 3
        || (values.is_empty() && surface.material == super::super::model::Material::Titanium)
    {
        return None;
    }
    static BASE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    let mut pixels = if values.is_empty() {
        decode(super::dock(state, ms))?
    } else {
        BASE.get_or_init(|| decode(super::dock("idle", 0)))
            .as_ref()?
            .clone()
    };
    surface.apply(&mut pixels, SIZE as usize, 26, state, ms);
    if !values.is_empty() {
        tint(&mut pixels, values)?;
    }
    encode(&pixels)
}

fn tint(pixels: &mut [u8], values: &[u8]) -> Option<()> {
    for point in MASK.chunks_exact(5) {
        let x = usize::from(point[0]);
        let y = usize::from(point[1]);
        let lane = usize::from(point[2]);
        let along = usize::from(point[3]);
        let alpha = u16::from(point[4]);
        let (slot, threshold) = match (values.len(), lane) {
            (1, _) => (0, (100 * lane + along) / 3),
            (2, 1 | 2) => (1, (100 * (lane - 1) + along) / 2),
            _ => (lane, along),
        };
        let color = if usize::from(*values.get(slot)?) > threshold {
            INKS[slot]
        } else {
            TRACK
        };
        let start = 4 * (y * SIZE as usize + x);
        for (old, new) in pixels[start..start + 3].iter_mut().zip(color) {
            *old = ((u16::from(*old) * (255 - alpha) + u16::from(new) * alpha) / 255) as u8;
        }
    }
    Some(())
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

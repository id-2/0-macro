//! Shade the sampled silhouettes using the same metallic stops as the web mark.
//! Only the bounded playback clock can move the light. No polling or tracking
//! the global pointer while Rox is in the background.
use super::super::model::Material;
use super::{track, tracks};

pub(super) struct Finish {
    pub(super) sky: [u8; 3],
    pub(super) base: [u8; 3],
    pub(super) shade: [u8; 3],
    pub(super) specular: [u8; 3],
    pub(super) opacity: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct Surface {
    pub(in super::super) material: Material,
    pub(in super::super) reflections: bool,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Surface {
    pub(in super::super) fn apply(
        self,
        pixels: &mut [u8],
        size: usize,
        inset: usize,
        state: &str,
        ms: u64,
    ) {
        let p = match self.material {
            Material::Titanium => return,
            Material::Clear => tracks::CLEAR,
            Material::Frost => tracks::FROST,
            Material::Prism => tracks::PRISM,
        };
        let duration = track(state).0;
        let phase = if self.reflections {
            (ms % duration) as f32 / duration as f32
        } else {
            0.0
        };
        let light = 0.39 + 0.32 * (std::f32::consts::TAU * phase).sin();
        let scale = 1.0 / (size - 2 * inset) as f32;
        for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            // Keep the red failure mark and transparent padding intact.
            if pixel[3] == 0 || pixel[0] > pixel[1] {
                continue;
            }
            let x = (i % size) as f32 * scale - inset as f32 * scale;
            let y = (i / size) as f32 * scale - inset as f32 * scale;
            let edge = (2.0 * x - 1.0).abs().max((2.0 * y - 1.0).abs());
            let rim = ((edge - 0.90) * 10.0).clamp(0.0, 1.0);
            let glint = (1.0 - (0.4 * x + 0.6 * y - light).abs() * 11.0).max(0.0);
            // The titanium pack has disjoint red ranges for the mark
            // (50..137) and the plate (190..255). Blend antialiased edges.
            let red = f32::from(pixel[0]);
            let plate = ((red - 139.0) / 51.0).clamp(0.0, 1.0);
            let metal = ((red - 50.0) / 100.0).clamp(0.0, 1.0);
            for (c, channel) in pixel[..3].iter_mut().enumerate() {
                let ink = mix(p.shade[c].into(), p.specular[c].into(), metal);
                let bg = mix(p.sky[c].into(), p.base[c].into(), y * y);
                let color = mix(ink, bg, plate);
                let shine = (0.28 * glint + 0.6 * rim).min(1.0);
                *channel = mix(color, 255.0, shine).round() as u8;
            }
            let transparency = (1.0 - p.opacity) * plate * (1.0 - rim) * (1.0 - glint);
            pixel[3] = (f32::from(pixel[3]) * (1.0 - transparency)).round() as u8;
        }
    }
}

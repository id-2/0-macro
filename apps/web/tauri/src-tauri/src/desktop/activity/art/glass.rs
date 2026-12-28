//! The plate alone reflects light. Black coverage in each source mask always
//! maps to the same flat ink, including at the brightest point of the sweep.
use super::super::model::Material;
use super::tracks;

pub(super) struct Finish {
    pub(super) sky: [u8; 3],
    pub(super) base: [u8; 3],
    pub(super) ink: [u8; 3],
    pub(super) opacity: f32,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in super::super) struct Surface {
    pub(in super::super) material: Material,
    pub(in super::super) reflections: bool,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Surface {
    pub(super) fn apply(self, pixels: &mut [u8], size: usize, inset: usize, ms: u64) {
        let p = match self.material {
            Material::Clear => tracks::CLEAR,
            Material::Frost => tracks::FROST,
            Material::Prism => tracks::PRISM,
        };
        let phase = (ms % tracks::PERIOD_MS) as f32 / tracks::PERIOD_MS as f32;
        let light = 0.39 + 0.32 * (std::f32::consts::TAU * phase).sin();
        let scale = 1.0 / (size - 2 * inset) as f32;
        for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            if pixel[3] == 0 {
                continue;
            }
            let x = ((i % size) as f32 + 0.5 - inset as f32) * scale;
            let y = ((i / size) as f32 + 0.5 - inset as f32) * scale;
            let shine = if self.reflections {
                0.28 * (1.0 - (0.4 * x + 0.6 * y - light).abs() * 6.0).max(0.0)
            } else {
                0.0
            };
            let plate = f32::from(pixel[0]) / 255.0;
            for (c, channel) in pixel[..3].iter_mut().enumerate() {
                let bg = mix(p.sky[c].into(), p.base[c].into(), y * y);
                *channel = mix(p.ink[c].into(), mix(bg, 255.0, shine), plate).round() as u8;
            }
            let transparency = (1.0 - p.opacity) * plate * (1.0 - shine);
            pixel[3] = (f32::from(pixel[3]) * (1.0 - transparency)).round() as u8;
        }
    }
}

//! Well group colours.

use egui::Color32;

use super::model::WELL_COLOURS;

/// Name, light fill and dark fill: pale in light and deep in dark so body text
/// reads on both.
const COLOURS: [(&str, u32, u32); WELL_COLOURS as usize] = [
    ("Blue", 0xa9d3f0, 0x1f5273),
    ("Orange", 0xf6c98a, 0x754c14),
    ("Green", 0x9fdcc4, 0x1d5e47),
    ("Yellow", 0xf0e487, 0x5e5610),
    ("Purple", 0xe3bfd6, 0x66385a),
    ("Red", 0xf3ad9a, 0x7a3425),
    ("Grey", 0xcbcfc6, 0x4b514b),
    ("Indigo", 0xc1c0f0, 0x413e7d),
];

pub fn name(index: u8) -> &'static str {
    COLOURS[usize::from(index) % COLOURS.len()].0
}

pub fn fill(dark: bool, index: u8) -> Color32 {
    let (_, light, deep) = COLOURS[usize::from(index) % COLOURS.len()];
    let [_, r, g, b] = if dark { deep } else { light }.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

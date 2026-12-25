//! Pictures of the glutton, the worm and the engine.

use crate::art::Pic;
use crate::art_foes::paint;
use crate::gen::Foe;

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    let (w, h, dark, light) = match f {
        Foe::Glutton => (38, 26, 0x2F7A3A, 0x8BE06A),
        Foe::Worm => (22, 20, 0x5A1F2C, 0xC06A5E),
        _ => (42, 36, 0x4E3A1C, 0xD8B25C),
    };
    vec![paint(w, h, |x, y| {
        let (dx, dy) = ((2 * x + 1 - w) as f32 / w as f32, (2 * y + 1 - h) as f32 / h as f32);
        (dx * dx + dy * dy < 1.0).then_some(if dx + dy < 0.0 { light } else { dark })
    })]
}
